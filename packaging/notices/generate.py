"""Refresh the Cargo section of THIRD_PARTY_NOTICES.md using Python 3.10+.

Prime the cache once with cargo fetch --locked and a --target for each TARGETS entry.
Run python packaging/notices/generate.py [--check] at the repository root.
The native inventory and its original notices are maintained separately in that file.
"""

import argparse
import json
import re
import subprocess
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NOTICES = ROOT / "THIRD_PARTY_NOTICES.md"
TARGETS = ("x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-unknown-linux-gnu")
START = "<!-- cargo-notices -->"
END = "<!-- native-licenses -->"

# Some third-party notices exist only in source comments. Review these ranges on upgrade.
SOURCE_NOTICES = {
    ("ab_glyph_rasterizer", "0.1.10"): [("raster.rs", 1, 18)],
    ("accesskit", "0.24.1"): [("lib.rs", 1, 9), ("geometry.rs", 1, 10)],
    ("color_quant", "1.1.0"): [("lib.rs", 2, 49)],
    ("cursor-icon", "1.2.0"): [("lib.rs", 34, 102)],
    ("futures-channel", "0.3.34"): [("mpsc/queue.rs", 1, 26)],
    ("glib", "0.22.11"): [("lib.rs", 63, 66)],
    ("image", "0.25.10"): [("lib.rs", 293, 298)],
    ("libm", "0.2.16"): [
        ("math/acos.rs", 1, 11), ("math/exp.rs", 1, 10), ("math/k_tan.rs", 1, 9),
        ("math/exp2.rs", 1, 25), ("math/cbrt.rs", 1, 5),
    ],
    ("muldiv", "1.0.1"): [("lib.rs", 1, 3)],
    ("winit", "0.30.13"): [("keyboard.rs", 3, 70)],
    ("x11rb", "0.13.2"): [("cursor/find_cursor.rs", 3, 8)],
}


def cargo(command, *args):
    return subprocess.check_output(
        ["cargo", command, "--locked", "--offline", *args], cwd=ROOT, encoding="utf-8"
    )


def inventory():
    packages = {}
    roles = defaultdict(lambda: ["–"] * len(TARGETS))
    for i, target in enumerate(TARGETS):
        meta = cargo("metadata", "--format-version=1", "--filter-platform", target)
        for p in json.loads(meta)["packages"]:
            packages[p["name"], p["version"]] = p
        # Each successive graph includes the previous one. Keep the narrowest role.
        for role, edges in (("N", "normal,no-proc-macro"), ("B", "normal,build"), ("D", "normal,build,dev")):
            tree = cargo("tree", "--target", target, "--prefix", "none", "--edges", edges)
            for line in tree.splitlines():
                name, version, *_ = line.split()
                key = name, version.removeprefix("v")
                p = packages[key]
                if Path(p["manifest_path"]) == ROOT / "Cargo.toml":
                    continue
                if p["source"] != "registry+https://github.com/rust-lang/crates.io-index" or not p["license"]:
                    raise ValueError(f"Review source and license of {key}")
                if roles[key][i] == "–":
                    roles[key][i] = role
    return packages, roles


def license_files(crate):
    for path in sorted(crate.rglob("*"), key=lambda f: f.as_posix()):
        if "tests" in path.relative_to(crate).parts or path.suffix == ".rs":
            continue
        named = re.match(r"^(LICEN[CS]ES?|NOTICES?|COPYING|COPYRIGHTS?|UNLICENSE|AUTHORS)([.-]|$)", path.name, re.I)
        font = crate.name.startswith("epaint_default_fonts-") and path.parent.name == "fonts" and path.suffix == ".txt"
        if (named or font or path.parent.name == "LICENSES") and path.is_file():
            yield path


def protocol_notices(crate):
    for xml in sorted(crate.rglob("*.xml"), key=lambda f: f.as_posix()):
        path = xml.relative_to(crate)
        if "tests" not in path.parts:
            text = ET.parse(xml).findtext("copyright")
            if text:
                yield path.as_posix() + "\n" + text.strip()


def generate():
    packages, roles = inventory()
    if missing := SOURCE_NOTICES.keys() - roles.keys():
        raise ValueError(f"Review inline license notices for changed dependencies: {sorted(missing)}")
    rows = [
        "## Gói Rust theo nền tảng",
        "",
        "Mỗi liên kết trỏ đến phiên bản trên crates.io ghi trong `Cargo.lock`. W là Windows x64 MSVC, M là macOS arm64, L là Linux x64 GNU.",
        "N là phụ thuộc thông thường, B chỉ xuất hiện khi tính thêm phụ thuộc dựng và macro thủ tục, D chỉ xuất hiện khi tính thêm phụ thuộc phát triển. Dấu – nghĩa là ngoài cây của đích đó.",
        "Cây Cargo dùng tính năng mặc định của LiveR. Đây là phạm vi rà soát mã, không phải danh sách ký hiệu còn lại trong tệp thực thi.",
        "",
        "| Đích | N | B | D |",
        "|---|---:|---:|---:|",
    ]
    for i, target in enumerate(TARGETS):
        counts = [str(sum(r[i] == role for r in roles.values())) for role in "NBD"]
        rows.append(f"| `{target}` | " + " | ".join(counts) + " |")
    rows.extend([
        "",
        "Văn bản kèm theo gồm cả thông báo trong thư mục con, phần bản quyền của các định nghĩa giao thức Wayland và một số điều khoản chỉ ghi trong mã nguồn (mã S). Không lấy dữ liệu từ thư mục tests của crate.",
        "",
        "Giữ nguyên biểu thức giấy phép do crate khai báo, gồm cả cách viết cũ dùng dấu /. Với `self_cell` dùng nhánh Apache-2.0. Mã C dẫn đến văn bản bên dưới. Dấu † chỉ crate thiếu tệp giấy phép riêng ở thư mục gốc của bản tải về. Xem ghi chú bổ sung ở phần cuối.",
        "",
        "| Crate và phiên bản | W | M | L | Khai báo | Văn bản |",
        "|---|:-:|:-:|:-:|---|---|",
    ])
    texts = {}
    excerpts = []
    apache = None
    for n, v in sorted(roles):
        p = packages[n, v]
        crate = Path(p["manifest_path"]).parent
        files = list(license_files(crate))
        refs = []
        for file in files:
            if n == "self_cell" and file.name == "LICENSE-GPLv2":
                continue
            body = "\n".join(line.rstrip() for line in file.read_text(encoding="utf-8-sig").splitlines()).strip()
            # The standard Apache text is included once. Preserve custom copyright lines.
            if body.startswith("Apache License") and "LLVM Exceptions" not in body:
                if n == "winit":
                    apache = body
                body = "\n".join(s.strip() for s in body.splitlines() if re.match(r"^\s*Copyright (?!\[yyyy\]|\{yyyy\})", s))
                if not body:
                    continue
            refs.append(texts.setdefault(body, f"C{len(texts) + 1:03}"))
        if n.startswith("wayland-"):
            xml = "\n\n".join(protocol_notices(crate))
            if xml:
                body = "\n".join(line.expandtabs().rstrip() for line in xml.splitlines())
                refs.append(texts.setdefault(body, f"C{len(texts) + 1:03}"))
        if "Apache-2.0" in p["license"] and p["license"] != "Apache-2.0 WITH LLVM-exception":
            refs.append("Apache")
        for path, first, last in SOURCE_NOTICES.get((n, v), []):
            lines = (crate / "src" / path).read_text(encoding="utf-8").splitlines()[first - 1:last]
            body = "\n".join(line.rstrip() for line in lines)
            assert len(lines) == last - first + 1 and "copyright" in body.lower(), (n, v, path)
            code = f"S{len(excerpts) + 1:03}"
            excerpts.append((code, f"{n} {v} · src/{path} · {first}–{last}", body))
            refs.append(code)
        refs = [f"[{code}](#{code.lower()})" for code in refs]
        if not any(f.parent == crate for f in files):
            refs.append("†")
        roles_text = " | ".join(roles[n, v])
        rows.append(f"| [{n} {v}](https://crates.io/crates/{n}/{v}) | {roles_text} | `{p['license']}` | {', '.join(refs)} |")
    assert apache and "END OF TERMS AND CONDITIONS" in apache
    rows.extend(["", "## Văn bản từ các gói Rust", "", "### Apache", "", "````text", apache, "````", ""])
    for body, code in texts.items():
        rows.extend([f"### {code}", "", "````text", body, "````", ""])
    rows.extend(["## Thông báo trong mã nguồn Rust", ""])
    for code, source, body in excerpts:
        rows.extend([f"### {code}", "", source, "", "````text", body, "````", ""])
    return "\n".join(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if the checked-in inventory differs")
    options = parser.parse_args()
    old = NOTICES.read_text(encoding="utf-8")
    before, rest = old.split(START)
    _, after = rest.split(END)
    new = before + START + "\n\n" + generate() + "\n" + END + after
    if options.check:
        if new != old:
            raise SystemExit(f"Stale {NOTICES.name}. Run {Path(__file__).name} without --check.")
    else:
        NOTICES.write_text(new, encoding="utf-8", newline="\n")
