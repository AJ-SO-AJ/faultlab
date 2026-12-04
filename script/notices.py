"""Generate dependency license notices for the three desktop release targets."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
DESKTOP = ROOT / "apps/desktop"
MANIFEST = DESKTOP / "src-tauri/Cargo.toml"
TARGETS = ("aarch64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu")
LICENSE_NAME = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)(?:[._-]|$)", re.I)


def command(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, text=True)


def cargo_packages():
    args = ("--manifest-path", str(MANIFEST), "--locked")
    packages = json.loads(command("cargo", "metadata", *args, "--format-version=1"))["packages"]
    used = set()
    for target in TARGETS:
        graph = command("cargo", "tree", *args, "--target", target, "-e", "normal", "--prefix", "none")
        used.update(re.findall(r"^(\S+) v(\S+)", graph, re.M))
    for package in packages:
        name, version = package["name"], package["version"]
        if package["source"] and (name, version) in used:
            yield (
                f"{name} {version}", package["license"] or "See license files",
                f"https://crates.io/crates/{name}/{version}",
                Path(package["manifest_path"]).parent, package["license_file"],
            )


def npm_packages():
    npm = "npm.cmd" if os.name == "nt" else "npm"
    graph = json.loads(command(npm, "ls", "--omit=dev", "--all", "--json", cwd=DESKTOP))
    names = set()

    def visit(node):
        for name, dependency in node.get("dependencies", {}).items():
            names.add(name)
            visit(dependency)

    visit(graph)
    for name in sorted(names):
        folder = DESKTOP / "node_modules" / name
        package = json.loads((folder / "package.json").read_text(encoding="utf-8"))
        version = package["version"]
        yield (f"{name} {version}", package["license"], f"https://www.npmjs.com/package/{name}/v/{version}", folder, None)


def license_text(path):
    content = path.read_text(encoding="utf-8", errors="replace")
    return "\n".join(line.rstrip() for line in content.splitlines()).strip()


def main():
    texts = {}
    lines = [
        "FaultLab third-party notices",
        "",
        "These notices cover the Rust runtime dependency union across the three desktop",
        "targets and the production frontend packages. The package links give access to",
        "the corresponding source releases, including MPL-covered dependencies.",
        "",
    ]
    packages = [*cargo_packages(), *npm_packages()]
    for name, license_id, source, folder, explicit in sorted(packages):
        files = {path for path in folder.iterdir() if path.is_file() and LICENSE_NAME.match(path.name)}
        if explicit:
            files.add(folder / explicit)
        refs = []
        for file in sorted(files):
            body = license_text(file)
            key = hashlib.sha256(body.encode()).hexdigest()[:12]
            texts.setdefault(key, body)
            refs.append(f"{file.name} [{key}]")
        if not refs:
            readme = next((path for path in sorted(folder.iterdir()) if path.is_file() and path.name.lower().startswith("readme")), None)
            if readme:
                body = license_text(readme)
                key = hashlib.sha256(body.encode()).hexdigest()[:12]
                texts.setdefault(key, body)
                refs.append(f"{readme.name} [{key}]")
        lines.extend([f"{name} | {license_id}", source, ", ".join(refs) or "See the source package.", ""])
    for key, text in sorted(texts.items()):
        lines.extend([f"===== {key} =====", text, ""])
    (ROOT / "THIRD_PARTY_NOTICES.txt").write_text("\n".join(lines), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
