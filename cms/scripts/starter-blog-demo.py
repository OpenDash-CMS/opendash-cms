#!/usr/bin/env python3
"""Reproducible Starter demo. Owner-managed live-main is outside this CLI."""
import argparse
import json
from pathlib import Path
import sys
import time
from starter_blog import ROOT
from starter_blog.api import running_server
from starter_blog.capture import capture
from starter_blog.fixtures import inspect_live
from starter_blog.receipts import site_path, load_receipt, public_receipt
from starter_blog.seed import seed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command',choices=['seed','inspect','serve','capture'])
    parser.add_argument('--run-name',required=True)
    parser.add_argument('--binary',type=Path,default=ROOT/'cms/target/debug/opendash')
    parser.add_argument('--port',type=int,default=18767)
    args = parser.parse_args()
    try:
        site = site_path(args.run_name)
        if args.port==18766:
            raise ValueError('Port 18766 is reserved for Owner-managed live-main')
        if args.command=='seed':
            site, result = seed(args.binary,args.run_name)
            print(json.dumps(result,ensure_ascii=False,indent=2))
            print(f'Private credentials: {site / "seed-meta.json"}',file=sys.stderr)
        elif args.command=='inspect':
            receipt = load_receipt(site)
            with running_server(args.binary,site) as api:
                api.login(**receipt['credentials']['admin'])
                result = {**public_receipt(receipt),'inspection':inspect_live(api,receipt)}
            print(json.dumps(result,ensure_ascii=False,indent=2))
        elif args.command=='capture':
            print(capture(args.binary,site))
        else:
            load_receipt(site)
            with running_server(args.binary,site,args.port) as api:
                print(f'Starter demo: {api.base}',flush=True)
                while True:
                    time.sleep(.5)
        return 0
    except KeyboardInterrupt:
        return 0
    except Exception as error:
        print(f'Starter demo failed: {error}',file=sys.stderr)
        return 1


if __name__=='__main__':
    raise SystemExit(main())
