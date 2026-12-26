#!/usr/bin/env python3
"""Fail-closed release gate, using the native app's archive verifier."""
from __future__ import annotations
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
PLATFORMS = ('darwin-aarch64', 'windows-x86_64', 'linux-x86_64')

def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--manifest', type=Path, required=True)
    parser.add_argument('--artifacts', type=Path, required=True)
    parser.add_argument('--tag', required=True)
    # The verifier checks every platform's archive the same way on any host, so
    # build it for the runner's own target to reuse that job's compiled crates.
    parser.add_argument('--rust-target', default='aarch64-apple-darwin')
    parser.add_argument('--platform', action='append', choices=PLATFORMS, dest='platforms')
    args = parser.parse_args()
    config = ROOT / 'src-tauri/tauri.conf.json'
    version = json.loads(config.read_text())['version']
    if args.tag != f'v{version}':
        raise ValueError('Release tag does not match production config')
    platforms = args.platforms or ['darwin-aarch64']
    if len(set(platforms)) != len(platforms):
        raise ValueError('Each platform is verified once')
    manifest = json.loads(args.manifest.read_text())
    # A release must not quietly drop a platform users already update from.
    missing = [p for p in platforms if p not in manifest.get('platforms', {})]
    if missing:
        raise ValueError(f'Updater manifest is missing {", ".join(missing)}')
    for platform in platforms:
        subprocess.run(['cargo', 'run', '--release', '--target', args.rust_target, '--locked',
                        '--manifest-path', str(ROOT / 'src-tauri/Cargo.toml'),
                        '--features', 'updater-tools', '--bin', 'verify-update', '--',
                        '--config', str(config), '--manifest', str(args.manifest.resolve()),
                        '--artifacts', str(args.artifacts.resolve()), '--target', platform], check=True)

if __name__ == '__main__':
    main()
