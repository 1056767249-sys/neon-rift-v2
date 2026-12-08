#!/usr/bin/env python3
"""把 dist/ 里的 .gzl 写进掌机 TF 卡的 ext4 数据分区。

    python scripts/card-install.py --disk 2
    python scripts/card-install.py --disk 2 --list     只打印分区，不写

不经过 PowerShell 传参 —— 它会把 JSON 里的双引号吃掉，gizlet-card 收到的
就不是一个 JSON 对象了。
"""

import argparse
import hashlib
import json
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# gizlet-card 是 gizlet/card-tool 的发行二进制，不进仓库；放到仓库旁边的
# tools/ 里，或让 GIZLET_CARD 指过去。
EXE = pathlib.Path(os.environ.get("GIZLET_CARD") or ROOT.parent / "tools" / "gizlet-card.exe")


def run(args, **kw):
    # gizlet-card 打印 UTF-8；不给 encoding 时 Windows 会按控制台代码页解码，
    # 中文报错直接抛 UnicodeDecodeError，把真正的失败原因盖掉。
    kw.setdefault("encoding", "utf-8")
    kw.setdefault("errors", "replace")
    return subprocess.run([str(EXE)] + args, capture_output=True, text=True, **kw)


def partitions(disk):
    """[(number, offset_bytes, size_bytes, letter, fstype)]"""
    # 先把手里的输出编码钉成 UTF-8，否则 PowerShell 5.1 按 GBK 吐出字节，
    # 用 UTF-8 读就会炸在卷标那一列。
    ps = (
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; $d=%d; Get-Partition -DiskNumber $d | ForEach-Object {"
        " $v = Get-Volume -Partition $_ -ErrorAction SilentlyContinue;"
        " '{0}|{1}|{2}|{3}|{4}' -f $_.PartitionNumber,$_.Offset,$_.Size,$v.DriveLetter,$v.FileSystem }"
    ) % disk
    out = subprocess.run(
        ["powershell", "-NoProfile", "-Command", ps],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    ).stdout
    rows = []
    for line in out.splitlines():
        line = line.strip()
        if line.count("|") != 4:
            continue
        num, off, size, letter, fs = line.split("|")
        rows.append((int(num), int(off), int(size), letter.strip(), fs.strip()))
    return rows


def unmount(letters):
    for letter in letters:
        if not letter:
            continue
        print(f"  卸载卷 {letter}:")
        subprocess.run(["mountvol", f"{letter}:", "/p"], capture_output=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--disk", type=int, required=True)
    ap.add_argument("--offset", type=int, default=0)
    ap.add_argument("--list", action="store_true")
    args = ap.parse_args()

    if not EXE.exists():
        sys.exit(f"找不到 gizlet-card.exe：{EXE}")

    rows = partitions(args.disk)
    if not rows:
        sys.exit(f"磁盘 {args.disk} 上没有分区。")
    print(f"磁盘 {args.disk}：")
    for num, off, size, letter, fs in rows:
        print(f"  分区 {num}  起 {off}  大小 {size // 1048576} MB  卷 {letter or '-'}  文件系统 {fs or '?'}")

    if args.list:
        return

    # 第 3 分区是数据区（Gizlet OS 的布局），没有盘符可挂就按它找。
    data = next((r for r in rows if r[0] == 3), None) or max(rows, key=lambda r: r[2])
    offset = args.offset or data[1]
    print(f"\n数据分区：第 {data[0]} 分区，偏移 {offset} 字节")

    # FAT 启动分区若还挂着，整盘拿不到写权限。
    unmount([r[3] for r in rows])

    pkg = max((ROOT / "dist").glob("*.gzl"), key=lambda p: p.stat().st_mtime)
    blob = pkg.read_bytes()
    sha = hashlib.sha256(blob).hexdigest()
    app = ""
    for line in (ROOT / "gizlet.toml").read_text(encoding="utf-8").splitlines():
        if line.startswith("id"):
            app = line.split('"')[1]
            break
    print(f"包：{pkg.name}  {len(blob)} 字节  id={app}")

    dev = ["--device", f"\\\\.\\PhysicalDrive{args.disk}", "--offset", str(offset)]

    chk = run(dev + ["check"])
    print(f"check: {chk.stdout.strip()}")
    if '"ok":false' in chk.stdout:
        sys.exit("check 没过，没敢写。")

    req = {"app": app, "src": str(pkg), "size": len(blob), "sha256": sha}
    print("\n写入中…… 不要拔卡。")
    ins = run(dev + ["install", json.dumps(req, separators=(",", ":"))])
    print(f"install: {ins.stdout.strip() or ins.stderr.strip()}")

    cls = run(dev + ["close"])
    print(f"close: {cls.stdout.strip()}")
    ok = '"ok":true' in ins.stdout
    print("\n完成。" if ok else "\n没装成，看上面的 error。")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
