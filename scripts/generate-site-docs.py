#!/usr/bin/env python3
"""Generate specification reference pages from Mitase's canonical graph."""

from __future__ import annotations

import json
import shutil
import subprocess
from pathlib import Path
from typing import Any


REPO_ROOT = Path(__file__).resolve().parents[1]
OUTPUT_ROOT = REPO_ROOT / "docs" / "reference" / "specification"

CATEGORY_METADATA = {
    "foundations": {
        "label": "Foundations and rules",
        "position": 1,
        "description": "The philosophy, policies, and requirements that shape repository intent.",
    },
    "capabilities": {
        "label": "Capabilities",
        "position": 2,
        "description": "The features that connect intent to repository artifacts.",
    },
    "contracts": {
        "label": "Contracts",
        "position": 3,
        "description": "The exact contracts and operations exposed by the semantic graph.",
    },
}

KIND_CATEGORIES = {
    "philosophy": "foundations",
    "policy": "foundations",
    "requirement": "foundations",
    "feature": "capabilities",
    "contract": "contracts",
    "operation": "contracts",
}


def display_name(value: str) -> str:
    return value.replace("_", " ").replace("-", " ").title()


def load_graph() -> dict[str, Any]:
    result = subprocess.run(
        ["cargo", "run", "--locked", "--quiet", "--", "report", "graph", "."],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(f"mitase report graph failed:\n{result.stderr}")
    envelope = json.loads(result.stdout)
    if envelope.get("schema_version") != "mitase/cli/v2" or envelope.get("operation") != "report graph":
        raise SystemExit("mitase report graph did not emit the expected v2 envelope")
    graph = envelope.get("data", {})
    if (
        graph.get("contract_version") != "mitase/graph-report/v1"
        or not isinstance(graph.get("items"), list)
        or not isinstance(graph.get("profiles"), list)
    ):
        raise SystemExit("mitase report graph omitted its v1 items or profile assessments")
    return graph


def format_scalar(value: object, indent: int) -> list[str]:
    prefix = "  " * indent
    if value in ("", None):
        return [f"{prefix}- (empty)"]

    text = str(value).replace("<", "&lt;").replace(">", "&gt;")
    text = text.replace("{", "&#123;").replace("}", "&#125;")
    if "\n" not in text:
        return [f"{prefix}- {text}"]

    lines = [f"{prefix}- |"]
    lines.extend(f"{prefix}  {line}" if line else f"{prefix}  " for line in text.strip().splitlines())
    return lines


def render_value(value: object, indent: int = 0) -> list[str]:
    prefix = "  " * indent

    if isinstance(value, dict):
        if not value:
            return [f"{prefix}- (empty mapping)"]

        lines: list[str] = []
        for key, nested in value.items():
            if isinstance(nested, (dict, list)):
                lines.append(f"{prefix}- **{key}**:")
                lines.extend(render_value(nested, indent + 1))
            else:
                scalar_lines = format_scalar(nested, indent + 1)
                if len(scalar_lines) == 1 and not scalar_lines[0].strip().endswith("|"):
                    lines.append(f"{prefix}- **{key}**: {scalar_lines[0].strip()[2:]}")
                else:
                    lines.append(f"{prefix}- **{key}**:")
                    lines.extend(scalar_lines)
        return lines

    if isinstance(value, list):
        if not value:
            return [f"{prefix}- (empty list)"]

        lines: list[str] = []
        for item in value:
            if isinstance(item, (dict, list)):
                lines.append(f"{prefix}-")
                nested_lines = render_value(item, indent + 1)
                if nested_lines:
                    first, *rest = nested_lines
                    if first.strip().startswith("- "):
                        lines[-1] = f"{prefix}- {first.strip()[2:]}"
                    lines.extend(rest)
            else:
                lines.extend(format_scalar(item, indent))
        return lines

    return format_scalar(value, indent)


def write_item(item: dict[str, Any], category: str) -> tuple[str, str]:
    item_id = item["id"]
    output_relative = Path(category, f"{item_id}.md")
    output_path = OUTPUT_ROOT / output_relative
    output_path.parent.mkdir(parents=True, exist_ok=True)

    summary = item.get("summary") or item.get("description") or ""
    source = item.get("source", "")
    description = summary or f"{display_name(item['kind'])} from the canonical semantic graph."
    lines = [
        "---",
        f'title: "{item_id}"',
        f'description: "{description.replace(chr(34), chr(39))[:180]}"',
        "---",
        "",
        f"# {item_id}",
        "",
        f"> {display_name(item['kind'])} · `{source}`",
        "",
    ]
    if summary:
        lines.extend([summary, ""])

    projected = {
        key: value
        for key, value in item.items()
        if key not in {"id", "kind", "title", "summary", "description", "source"}
        and value not in (None, "", [], {})
    }
    for key, value in projected.items():
        lines.extend([f"## {display_name(key)}", ""])
        lines.extend(render_value(value))
        lines.append("")

    output_path.write_text("\n".join(lines), encoding="utf-8")
    return item_id, output_relative.with_suffix("").as_posix()


def write_category_metadata(category: str, metadata: dict[str, Any]) -> None:
    category_path = OUTPUT_ROOT / category
    category_path.mkdir(parents=True, exist_ok=True)
    category_path.joinpath("_category_.json").write_text(
        json.dumps(
            {
                "label": metadata["label"],
                "position": metadata["position"],
                "collapsible": True,
                "collapsed": True,
                "link": {"type": "doc", "id": f"reference/specification/{category}/index"},
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )


def write_category_index(category: str, items: list[dict[str, Any]]) -> None:
    metadata = CATEGORY_METADATA[category]
    lines = [
        "---",
        f'title: "{metadata["label"]}"',
        f'description: "{metadata["description"]}"',
        f'sidebar_position: {metadata["position"]}',
        "---",
        "",
        f"# {metadata['label']}",
        "",
        metadata["description"],
        "",
    ]
    for item in items:
        lines.append(f"- [{item['id']}](./{item['id']}.md)")
    lines.append("")
    category_path = OUTPUT_ROOT / category
    category_path.joinpath("index.md").write_text("\n".join(lines), encoding="utf-8")
    write_category_metadata(category, metadata)


def write_index(categories: dict[str, list[dict[str, Any]]], sources: list[str]) -> None:
    lines = [
        "---",
        'title: "Specification Reference"',
        'description: "Generated pages from Mitase’s canonical semantic graph."',
        "---",
        "",
        "# Specification Reference",
        "",
        "These pages project `mitase report graph` output. The generator does not parse or restate authoring YAML.",
        "They document the shared authored graph; profile-specific resolution and Proof status vary by inventory profile and snapshot, so use the machine-readable `mitase report graph` projection for those facts.",
        "",
        "## Browse by purpose",
        "",
    ]
    for category, items in categories.items():
        if items:
            lines.append(f"- [{CATEGORY_METADATA[category]['label']}]({category}/index.md)")
    lines.extend(["", "## Canonical sources", ""])
    lines.extend(f"- `{source}`" for source in sources)
    lines.append("")
    (OUTPUT_ROOT / "index.md").write_text("\n".join(lines), encoding="utf-8")

    (OUTPUT_ROOT / "_category_.json").write_text(
        json.dumps(
            {
                "label": "Specification reference",
                "position": 1,
                "collapsible": True,
                "collapsed": True,
                "link": {"type": "doc", "id": "reference/specification/index"},
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )


def main() -> None:
    graph = load_graph()
    items = sorted(graph["items"], key=lambda item: (item["kind"], item["id"]))
    categories: dict[str, list[dict[str, Any]]] = {
        category: [] for category in CATEGORY_METADATA
    }
    source_paths: set[str] = set()

    for item in items:
        category = KIND_CATEGORIES.get(item.get("kind"))
        if category is None:
            raise SystemExit(f"no documentation category for graph kind {item.get('kind')!r}")
        categories[category].append(item)
        if item.get("source"):
            source_paths.add(item["source"])

    if OUTPUT_ROOT.exists():
        shutil.rmtree(OUTPUT_ROOT)
    OUTPUT_ROOT.mkdir(parents=True, exist_ok=True)

    for category, category_items in categories.items():
        if not category_items:
            continue
        for item in category_items:
            write_item(item, category)
        write_category_index(category, category_items)

    write_index(categories, sorted(source_paths))


if __name__ == "__main__":
    main()
