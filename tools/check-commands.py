#!/usr/bin/env python3
"""Fails when the UI calls a backend command that isn't registered (or isn't defined).

A missing registration still compiles, and only shows up as "Command ... not found" in the app.
"""
import pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent / "launcher"
ui = "\n".join(p.read_text(encoding="utf-8") for p in (root / "src").rglob("*.ts"))
called = set(re.findall(r"invoke\s*(?:<[^()]*?>)?\s*\(\s*['\"]([a-z_0-9]+)['\"]", ui))

main = (root / "src-tauri" / "src" / "main.rs").read_text(encoding="utf-8")
handler = re.search(r"generate_handler!\s*\[(.*?)\]", main, re.S)
if not handler:
    sys.exit("check-commands: generate_handler! list not found in main.rs")
registered = {n.split("::")[-1] for n in re.findall(r"[A-Za-z_][\w:]*", handler.group(1))}
defined = set(re.findall(r"#\[tauri::command\]\s*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)", main))

problems = []
for name in sorted(called - registered):
    problems.append(f"UI calls '{name}' but it isn't in generate_handler!")
for name in sorted(registered - defined):
    problems.append(f"'{name}' is registered but has no #[tauri::command] fn in main.rs")
for name in sorted(defined - registered):
    problems.append(f"'{name}' is a #[tauri::command] but isn't registered")
if problems:
    print("\n".join(problems))
    sys.exit(1)
print(f"check-commands: {len(called)} UI commands, all registered")
