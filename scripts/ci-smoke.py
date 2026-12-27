#!/usr/bin/env python3
"""Run real native artifacts in their isolated CI identity and require a WebView/IPC handshake."""
from __future__ import annotations

import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import uuid

ROOT = Path(__file__).resolve().parents[1]


def one(paths) -> Path:
    matches = list(paths)
    if len(matches) != 1:
        raise ValueError(f"Expected one artifact, found: {matches}")
    return matches[0]


def handshake(executable: Path, output: Path) -> None:
    token = uuid.uuid4().hex
    env = dict(os.environ, ZEYTUN_CI_SMOKE_TOKEN=token, ZEYTUN_CI_SMOKE_OUTPUT=str(output))
    # A unique output prevents stale evidence from making a failed launch pass.
    output.unlink(missing_ok=True)
    with output.with_suffix(".log").open("w", encoding="utf-8") as log:
        try:
            command = [str(executable), "--ci-smoke-test"]
            # Headless Linux runners have no display for the WebView: give it a virtual one.
            if os.name == "posix" and os.uname().sysname == "Linux" and not os.environ.get("DISPLAY"):
                command = ["xvfb-run", "-a", "dbus-run-session", "--", *command]
            subprocess.run(command, env=env, stdout=log,
                           stderr=subprocess.STDOUT, check=True, timeout=60)
        except (subprocess.SubprocessError, OSError):
            print(output.with_suffix(".log").read_text(encoding="utf-8", errors="replace"))
            if output.exists():
                print(output.read_text(encoding="utf-8", errors="replace"))
            raise
    result = json.loads(output.read_text(encoding="utf-8"))
    if result != dict(token=token, webview=True, assets=True, ipc=True):
        raise ValueError(f"Invalid WebView/IPC handshake: {result}")
    print(f"WebView, embedded assets and IPC passed: {executable}")


def check_core(directory: Path, platform: str) -> None:
    executable = one(directory.rglob("zeytun-core.exe" if platform == "windows" else "zeytun-core"))
    result = subprocess.run([str(executable), "version"], capture_output=True, text=True,
                            check=True, timeout=20)
    if not result.stdout.strip():
        raise ValueError("Bundled core did not report its version")
    library = {"windows": "libcronet.dll", "linux": "libcronet.so"}.get(platform)
    if library and not (executable.parent / library).is_file():
        raise ValueError(f"Bundled core is missing {library}")
    one(directory.rglob("geoip.mmdb"))
    print(result.stdout.strip())


@contextmanager
def installed_bundle(bundle: Path, platform: str, temporary: Path):
    if platform == "macos":
        mount = temporary / "mounted"
        mount.mkdir()
        subprocess.run(["hdiutil", "attach", "-nobrowse", "-readonly", "-mountpoint", str(mount), str(bundle)],
                       check=True, timeout=60)
        try:
            app = one(mount.glob("*.app"))
            # Exercise the copied application, as a user would install it from the DMG.
            installed = temporary / app.name
            shutil.copytree(app, installed, symlinks=True)
            yield installed / "Contents/MacOS/Zeytun", installed / "Contents/Resources"
        finally:
            subprocess.run(["hdiutil", "detach", str(mount)], check=True, timeout=30)
    elif platform == "linux":
        # Unpack the AppImage instead of mounting it: runners have no FUSE.
        # Its AppRun sets the library paths the app needs, so launch through it.
        installed = temporary / "appimage"
        installed.mkdir()
        copy = installed / bundle.name
        shutil.copy2(bundle, copy)
        copy.chmod(0o755)
        subprocess.run([str(copy), "--appimage-extract"], cwd=installed, check=True, timeout=120,
                       stdout=subprocess.DEVNULL)
        root = installed / "squashfs-root"
        yield root / "AppRun", root / "usr/lib"
    else:
        installed = temporary / "installed"
        subprocess.run([str(bundle), "/S", f"/D={installed}"], check=True, timeout=120)
        try:
            yield installed / "Zeytun.exe", installed
        finally:
            uninstaller = installed / "uninstall.exe"
            if uninstaller.exists():
                subprocess.run([str(uninstaller), "/S"], check=True, timeout=60)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target")
    parser.add_argument("--platform", choices=("macos", "windows", "linux"), required=True)
    parser.add_argument("--package", choices=("true", "false"))
    parser.add_argument("--profile", choices=("debug", "release"), default="debug")
    parser.add_argument("--verify-resources", type=Path)
    parser.add_argument("--verify-installer", type=Path,
                        help="Install a release installer quietly and check its bundled core")
    args = parser.parse_args()
    if args.verify_resources:
        check_core(args.verify_resources, args.platform)
        return
    if args.verify_installer:
        # Release builds have no smoke handshake, so check what the installer lays down.
        with tempfile.TemporaryDirectory(prefix="zeytun-release-") as directory:
            with installed_bundle(args.verify_installer, args.platform, Path(directory)) as (executable, resources):
                if not executable.is_file():
                    raise ValueError(f"Installer did not lay down {executable.name}")
                check_core(resources, args.platform)
        return
    if not args.target or args.package is None:
        parser.error("--target and --package are required for an application smoke test")
    artifacts = ROOT / "src-tauri/target" / args.target / args.profile
    results = ROOT / ".cache/smoke-results"
    results.mkdir(parents=True, exist_ok=True)
    if args.package == "true":
        pattern = {"macos": "dmg/*.dmg", "windows": "nsis/*-setup.exe",
                   "linux": "appimage/*.AppImage"}[args.platform]
        bundle = one((artifacts / "bundle").glob(pattern))
        with tempfile.TemporaryDirectory(prefix="zeytun-ci-") as directory:
            with installed_bundle(bundle, args.platform, Path(directory)) as (executable, resources):
                check_core(resources, args.platform)
                handshake(executable, results / "installed.json")
    else:
        executable = artifacts / ("Zeytun.exe" if args.platform == "windows" else "Zeytun")
        check_core(ROOT / "src-tauri/resources", args.platform)
        handshake(executable, results / "unbundled.json")


if __name__ == "__main__":
    main()
