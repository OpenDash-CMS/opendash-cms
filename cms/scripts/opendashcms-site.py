#!/usr/bin/env python3
"""Reproducible opendashcms.com site runner. Live-main (port 18766) is never touched."""
import argparse
import json
from pathlib import Path
import sys
import time

from opendashcms_site import DEFAULT_PORT, ROOT
from opendashcms_site.api import ensure_allowed_port, running_server
from opendashcms_site.fixtures import inspect_live
from opendashcms_site.receipts import load_receipt, public_receipt, site_path
from opendashcms_site.seed import seed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=['seed', 'inspect', 'serve'])
    parser.add_argument('--run-name', required=True)
    parser.add_argument('--binary', type=Path, default=ROOT / 'cms/target/debug/opendash')
    parser.add_argument('--port', type=int, default=DEFAULT_PORT)
    args = parser.parse_args()

    try:
        ensure_allowed_port(args.port)
        site = site_path(args.run_name)
        if args.command == 'seed':
            site, result = seed(args.binary, args.run_name)
            print(json.dumps(result, ensure_ascii=False, indent=2))
            print(f'Private credentials: {site / "seed-meta.json"}', file=sys.stderr)
        elif args.command == 'inspect':
            receipt = load_receipt(site)
            with running_server(args.binary, site, args.port if args.port != DEFAULT_PORT else 0) as api:
                api.login(**receipt['credentials']['admin'])
                result = {**public_receipt(receipt), 'inspection': inspect_live(api, receipt)}
            print(json.dumps(result, ensure_ascii=False, indent=2))
        else:
            load_receipt(site)
            with running_server(args.binary, site, args.port) as api:
                print(f'OpenDash CMS website: {api.base}', flush=True)
                print(f'OpenDash Admin Panel: {api.base}/admin/', flush=True)
                while True:
                    time.sleep(0.5)
        return 0
    except KeyboardInterrupt:
        return 0
    except Exception as error:
        print(f'opendashcms-site failed: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
