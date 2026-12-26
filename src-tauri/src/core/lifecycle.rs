use std::{path::Path, process::Command, sync::Arc};

use crate::{
    adapters::{
        clash_api::ClashApiClient, config_store::ConfigStore, system_proxy::SystemProxyManager,
        zeytun_core_process::ZeytunCoreProcessManager,
    },
    core::{
        compiler::{
            profile_converter::ProfileConverter, runtime_profile_compiler::RuntimeProfileCompiler,
        },
        dto::{
            BinaryCheck, CorePathsInfo, CorePreflightReport, CoreRuntimeStatus, RuntimePhase,
            ZeytunCore,
        },
        events::EventBus,
        zeytun_core_config::{ZeytunCoreConfigBuilder, SECRET},
    },
};

pub struct CoreLifecycle {
    runtime_status: CoreRuntimeStatus,
    events: Arc<EventBus>,

    compiler: RuntimeProfileCompiler,
    config_builder: ZeytunCoreConfigBuilder,
    process_manager: ZeytunCoreProcessManager,
    system_proxy_manager: SystemProxyManager,
    config_store: ConfigStore,
    clash_api: Option<ClashApiClient>,
    applied: Option<(ZeytunCore, u64)>,
}

pub(super) enum LiveRulesLayer {
    Permanent,
    Temp,
}

impl CoreLifecycle {
    pub fn new(
        binary_path: impl Into<std::path::PathBuf>,
        config_dir: impl Into<std::path::PathBuf>,
        events: Arc<EventBus>,
    ) -> Self {
        let binary_path = binary_path.into();
        // Probe the binary once and reuse the output: spawning `zeytun-core version`
        // is a subprocess, and this runs on construction and every reset().
        let version_output = read_binary_version_output(&binary_path);
        let has_tag = |tag: &str| {
            version_output
                .as_deref()
                .map(|output| {
                    output
                        .split([',', '\n', ' '])
                        .any(|part| part.trim() == tag)
                })
                .unwrap_or(false)
        };
        let include_clash_api = has_tag("with_clash_api");
        let include_v2ray_api = has_tag("with_v2ray_api");

        Self {
            runtime_status: CoreRuntimeStatus {
                phase: RuntimePhase::Idle,
                message: None,
                zeytun_core_pid: None,
                saved_profile_id: String::new(),
                saved_revision: 0,
                applied_profile_id: None,
                applied_revision: None,
                applied_mixed_port: None,
                pending_apply: true,
            },
            events,
            compiler: RuntimeProfileCompiler::new(),
            config_builder: ZeytunCoreConfigBuilder::new(include_clash_api, include_v2ray_api),
            process_manager: ZeytunCoreProcessManager::new(binary_path),
            system_proxy_manager: SystemProxyManager,
            config_store: ConfigStore::new(config_dir.into()),
            clash_api: None,
            applied: None,
        }
    }

    pub fn process_manager(&self) -> &ZeytunCoreProcessManager {
        &self.process_manager
    }

    pub fn preflight(&self, binary_path: &Path) -> CorePreflightReport {
        let paths = CorePathsInfo {
            app_data_dir: String::new(),
            resource_dir: None,
            core_dir: String::new(),
            bin_dir: String::new(),
            platform_bin_dir: String::new(),
            runtime_dir: String::new(),
            config_dir: String::new(),
            profile_path: String::new(),
        };

        let (found, executable) = check_binary_path(binary_path);
        let version = if found && executable {
            read_binary_version(binary_path)
        } else {
            None
        };

        let check_error = if !found {
            Some("binary not found".to_string())
        } else if !executable {
            Some("binary is not executable".to_string())
        } else {
            None
        };

        let mut errors = Vec::new();
        if let Some(err) = &check_error {
            errors.push(err.clone());
        }

        let checks = vec![BinaryCheck {
            name: "zeytun-core".to_string(),
            path: Some(binary_path.to_string_lossy().into_owned()),
            found,
            executable,
            required: Some(true),
            version,
            error: check_error,
        }];

        CorePreflightReport {
            ok: errors.is_empty(),
            platform: platform_key(),
            paths,
            checks,
            errors,
        }
    }

    pub fn start(
        &mut self,
        profile: &ZeytunCore,
        revision: u64,
    ) -> Result<CoreRuntimeStatus, String> {
        self.runtime_status.phase = RuntimePhase::Starting;
        self.runtime_status.message = Some("starting core".to_string());
        self.runtime_status.zeytun_core_pid = None;

        let profile_model = ProfileConverter::convert(profile);

        let runtime_profile = self
            .compiler
            .compile(&profile_model)
            .map_err(|e| format!("compile failed: {}", e))?;

        // A port another program holds would stop the core from starting.
        crate::core::control_ports::choose(&runtime_profile.inbound_mode.mixed.listen);

        let config = self
            .config_builder
            .build(&runtime_profile, &profile.outbound_mode)?;

        let config_path = self
            .config_store
            .write_zeytun_core_config(&runtime_profile.name, &config)?;

        self.process_manager
            .start(config_path.to_string_lossy().as_ref())?;

        // Emit lifecycle events for the inbound listeners
        let listen = &runtime_profile.inbound_mode.mixed.listen;
        let listen_port = runtime_profile.inbound_mode.mixed.listen_port;
        let host = if listen.is_empty() {
            "127.0.0.1"
        } else {
            listen
        };

        self.events
            .info("SOCKS5 proxy listening", format!("{host}:{listen_port}"));
        self.events
            .info("HTTP proxy listening", format!("{host}:{listen_port}"));

        if runtime_profile.inbound_mode.tun.is_some() {
            self.events.info("TUN interface active", "");
        }

        if self.config_builder.clash_api_enabled() {
            let listen = self
                .config_builder
                .default_clash_controller(&runtime_profile.inbound_mode);
            let secret = Some(SECRET.to_string());
            self.clash_api = Some(ClashApiClient::new(listen, secret));
        } else {
            self.clash_api = None;
        }

        // File write/spawn is not readiness: verify the authenticated controller
        // and the owned child before publishing the captured applied snapshot.
        if let Err(error) = self.wait_for_readiness() {
            let _ = self.process_manager.stop();
            let _ = self.system_proxy_manager.disable();
            self.clash_api = None;
            self.runtime_status.phase = RuntimePhase::Error;
            self.runtime_status.message = Some(error.clone());
            return Err(error);
        }

        // Force the clash runtime mode to match the profile's outbound_mode.
        // The core's cache_file may hold a stale mode from a previous session
        // (e.g. "rule") that overrides default_mode at Start. PATCH it now,
        // before any traffic flows, so clash_mode catch-all rules are correct
        // from the first connection.
        if let Some(clash) = self.clash_api.as_ref() {
            let mode_str = serde_json::to_value(profile.outbound_mode)
                .ok()
                .and_then(|v| v.as_str().map(|s| s.to_string()))
                .unwrap_or_else(|| "rule".to_string());
            clash
                .patch_config(&mode_str)
                .map_err(|_| "failed to apply startup mode".to_string())?;
        }

        // Live temp overlay (survives only in-core memory; re-push after start).
        // Config also bakes live_rules for cold start; push covers race before seed.
        Self::push_live_rules_to_clash(self.clash_api.as_ref(), profile);

        self.applied = Some((profile.clone(), revision));
        self.runtime_status.applied_profile_id = Some(profile.id.clone());
        self.runtime_status.applied_revision = Some(revision);
        self.runtime_status.applied_mixed_port = Some(listen_port);
        self.runtime_status.phase = RuntimePhase::Running;
        self.runtime_status.message = Some("core ready".into());
        self.runtime_status.zeytun_core_pid = self.process_manager.current_pid()?;
        if profile.local_proxy.system_proxy.unwrap_or(false) {
            if let Err(error) = self.system_proxy_manager.enable(host, listen_port) {
                self.events.warning("System proxy failed", error);
            }
        } else {
            let _ = self.system_proxy_manager.disable();
        }
        self.events.info("Core started", "zeytun-core ready");

        Ok(self.runtime_status.clone())
    }

    fn wait_for_readiness(&self) -> Result<(), String> {
        let clash = self
            .clash_api
            .as_ref()
            .ok_or("core readiness requires Clash API support")?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if !self.process_manager.is_running()? {
                // Give the pipe readers a moment to record the final lines.
                std::thread::sleep(std::time::Duration::from_millis(100));
                let output = self.process_manager.recent_output();
                let reason = output.lines().last().unwrap_or_default();
                return Err(if reason.is_empty() {
                    "core exited before readiness".into()
                } else {
                    format!("core exited before readiness: {reason}")
                });
            }
            let mut request = ureq::get(&format!("http://{}/proxies", clash.controller()))
                .timeout(std::time::Duration::from_secs(1));
            if let Some(secret) = clash.secret() {
                request = request.set("Authorization", &format!("Bearer {secret}"));
            }
            if request.call().is_ok() {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err("core readiness timed out".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    pub fn applied_profile(&self) -> Option<&ZeytunCore> {
        self.applied.as_ref().map(|(p, _)| p)
    }

    /// Acknowledge only the layer accepted by the live API. Writing the full
    /// saved config to disk does not apply pending inbounds, DNS or outbounds.
    pub(super) fn acknowledge_live_rules(
        &mut self,
        pushed: &ZeytunCore,
        saved: &ZeytunCore,
        revision: u64,
        layer: LiveRulesLayer,
    ) {
        if !self.is_running() {
            return;
        }
        let Some((applied, applied_revision)) = self.applied.as_mut() else {
            return;
        };
        if applied.id != pushed.id || applied.id != saved.id {
            return;
        }
        match layer {
            LiveRulesLayer::Permanent => {
                // FINAL is route.final in the static config, outside the overlay.
                let finals: Vec<_> = applied
                    .rules
                    .iter()
                    .filter(|r| matches!(r.kind, crate::core::dto::RuleType::Final))
                    .cloned()
                    .collect();
                applied.rules = pushed
                    .rules
                    .iter()
                    .filter(|r| !matches!(r.kind, crate::core::dto::RuleType::Final))
                    .cloned()
                    .chain(finals)
                    .collect();
            }
            LiveRulesLayer::Temp => {
                applied.temp_rules.clone_from(&pushed.temp_rules);
                applied.session_rules.clone_from(&pushed.session_rules);
            }
        }
        // Use the same semantic comparison as saved revisions: display metadata
        // and dynamic mode/selection controls must not create false differences.
        if crate::core::storage::runtime_intent(applied)
            == crate::core::storage::runtime_intent(saved)
        {
            *applied_revision = revision;
            self.runtime_status.applied_revision = Some(revision);
        }
    }

    #[cfg(test)]
    pub(super) fn assume_running_for_test(
        &mut self,
        profile: &ZeytunCore,
        revision: u64,
        clash: ClashApiClient,
    ) {
        self.applied = Some((profile.clone(), revision));
        self.runtime_status.phase = RuntimePhase::Running;
        self.runtime_status.applied_profile_id = Some(profile.id.clone());
        self.runtime_status.applied_revision = Some(revision);
        self.clash_api = Some(clash);
    }

    pub fn update_applied_selection(&mut self, policy_tag: &str, member_tag: &str) {
        if let Some((applied, _)) = self.applied.as_mut() {
            if let Some(policy) = applied.policies.iter_mut().find(|p| p.tag == policy_tag) {
                policy.selected_member_tag = Some(member_tag.to_string());
            }
        }
    }

    pub fn update_applied_mode(&mut self, mode: crate::core::dto::OutboundMode) {
        if let Some((applied, _)) = self.applied.as_mut() {
            applied.outbound_mode = mode;
        }
    }

    pub fn clash_api(&self) -> Option<&ClashApiClient> {
        self.clash_api.as_ref()
    }

    /// Compile + write config to disk without SIGHUP (live_rules bake for next
    /// restart). `fresh_start` is set when this pre-stages a start (no core of
    /// ours holds the control ports), so taken ports may be swapped.
    pub fn write_config_only(
        &mut self,
        profile: &ZeytunCore,
        fresh_start: bool,
    ) -> Result<std::path::PathBuf, String> {
        let profile_model = ProfileConverter::convert(profile);
        let runtime_profile = self
            .compiler
            .compile(&profile_model)
            .map_err(|e| format!("compile failed: {}", e))?;
        if fresh_start {
            crate::core::control_ports::choose(&runtime_profile.inbound_mode.mixed.listen);
        }
        let config = self
            .config_builder
            .build(&runtime_profile, &profile.outbound_mode)?;
        self.config_store
            .write_zeytun_core_config(&runtime_profile.name, &config)
    }

    pub fn reload(&mut self, profile: &ZeytunCore) -> Result<CoreRuntimeStatus, String> {
        let profile_model = ProfileConverter::convert(profile);

        let runtime_profile = self
            .compiler
            .compile(&profile_model)
            .map_err(|e| format!("compile failed: {}", e))?;

        let config = self
            .config_builder
            .build(&runtime_profile, &profile.outbound_mode)?;

        let config_path = self
            .config_store
            .write_zeytun_core_config(&runtime_profile.name, &config)?;

        self.process_manager
            .reload(config_path.to_string_lossy().as_ref())?;

        if let Some(clash_api) = self.clash_api.clone() {
            std::thread::spawn(move || {
                let _ = clash_api.close_all_connections();
            });
        }

        // SIGHUP recreates router → live_rules seeded from config; push still ok.
        Self::push_live_rules_to_clash(self.clash_api.as_ref(), profile);

        Ok(self.runtime_status.clone())
    }

    fn push_live_rules_to_clash(clash: Option<&ClashApiClient>, profile: &ZeytunCore) {
        let Some(clash) = clash else {
            return;
        };
        let body = match RuntimeProfileCompiler::live_rules_payload(profile, false) {
            Ok(body) => body.to_string(),
            Err(error) => {
                crate::clog!("[live-rules] validation failed: {error}");
                return;
            }
        };
        if let Err(e) = clash.put_live_rules(&body) {
            crate::clog!("[live-rules] push failed: {e:?}");
        }
    }

    pub fn set_system_proxy(&self, enabled: bool, profile: &ZeytunCore) -> Result<(), String> {
        if !enabled {
            return self.system_proxy_manager.disable();
        }
        if !self.process_manager.is_running()? {
            return Ok(()); // Saved preference takes effect on the next core start.
        }
        let host = match profile.local_proxy.listen.as_str() {
            "" | "0.0.0.0" | "::" => "127.0.0.1",
            other => other,
        };
        self.system_proxy_manager.enable(
            host,
            profile
                .local_proxy
                .mixed_port
                .unwrap_or(crate::core::constants::DEFAULT_MIXED_PORT),
        )
    }

    pub fn stop(&mut self) -> CoreRuntimeStatus {
        self.runtime_status.phase = RuntimePhase::Stopping;
        self.runtime_status.message = Some("stopping core".to_string());

        let _ = self.system_proxy_manager.disable();
        let _ = self.process_manager.stop();

        self.clash_api = None;
        self.runtime_status.phase = RuntimePhase::Idle;
        self.runtime_status.message = Some("core stopped".to_string());
        self.runtime_status.zeytun_core_pid = None;
        self.events.info("Core stopped", "");

        self.runtime_status.clone()
    }

    pub fn status(&mut self) -> CoreRuntimeStatus {
        if matches!(self.runtime_status.phase, RuntimePhase::Running)
            && !self.process_manager.is_running().unwrap_or(false)
        {
            self.runtime_status.phase = RuntimePhase::Idle;
            self.runtime_status.message = Some("process exited".to_string());
            self.runtime_status.zeytun_core_pid = None;
            self.events
                .error("Core stopped unexpectedly", "zeytun-core process exited");
        }

        self.runtime_status.clone()
    }

    pub fn is_running(&self) -> bool {
        matches!(self.runtime_status.phase, RuntimePhase::Running)
    }
}

fn check_binary_path(path: &Path) -> (bool, bool) {
    let found = path.exists();
    let executable = found && is_executable(path);
    (found, executable)
}

fn read_binary_version(path: &Path) -> Option<String> {
    let stdout = read_binary_version_output(path)?;
    let line = stdout.lines().next()?.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_string())
    }
}

fn read_binary_version_output(path: &Path) -> Option<String> {
    let output = Command::new(path).arg("version").output().ok()?;
    if !output.status.success() {
        return None;
    }

    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn platform_key() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}
