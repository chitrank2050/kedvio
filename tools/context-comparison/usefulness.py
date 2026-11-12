#!/usr/bin/env python3
"""Measure reviewed file/fact availability, with explicit follow-up context costs."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


def assess_bundle(records, question):
    contents = {record["path"]: record["content"] for record in records}
    return {"missing_files": sorted(set(question["required_files"]) - contents.keys()),
            "missing_facts": [fact["id"] for fact in question["facts"]
                              if fact["text"] not in contents.get(fact["file"], "")]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kedvio", type=Path, required=True)
    parser.add_argument("--corpora", type=Path, required=True)
    parser.add_argument("--questions", type=Path, default=Path(__file__).with_name("questions.json"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    binary = args.kedvio.resolve(strict=True)
    questions = json.loads(args.questions.read_text())
    report = {"schema": 1, "binary": str(binary), "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
              "questions_sha256": hashlib.sha256(args.questions.read_bytes()).hexdigest(), "cases": [],
              "limits": ["No model answers, semantic-equivalence claims, or Aider/Repomix selection comparison",
                         "Focus and required files are reviewed inputs, not automatically inferred from natural language",
                         "Tokens use ceil(serialized UTF-8 bytes/4), not a provider tokenizer; one timing observation per command"]}
    with tempfile.TemporaryDirectory(prefix="kedvio-usefulness-") as temporary:
        home = Path(temporary)
        env = {"HOME": str(home), "KEDVIO_ROOT": str(home / "state"), "PATH": "/usr/bin:/bin",
               "TMPDIR": str(home), "NO_COLOR": "1"}
        for question in questions["questions"]:
            corpus = args.corpora / question["language"]
            manifest = json.loads((corpus / "manifest.json").read_text())
            assert manifest["provenance"]["commit"] == question["commit"]
            workspace = home / question["language"]
            workspace.mkdir()
            for fixture in manifest["fixtures"]:
                source = corpus / fixture["source"]
                assert source.resolve().is_relative_to(corpus.resolve())
                assert hashlib.sha256(source.read_bytes()).hexdigest() == fixture["sha256"]
                destination = workspace / fixture["path"]
                assert destination.resolve().is_relative_to(workspace.resolve())
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, destination)
            for fact in question["facts"]:
                assert fact["text"] in (workspace / fact["file"]).read_text(), fact
            case = {"id": question["id"], "question": question["question"], "provenance": manifest["provenance"],
                    "manifest_sha256": hashlib.sha256((corpus / "manifest.json").read_bytes()).hexdigest(), "rows": []}

            def run(*arguments):
                start = time.monotonic()
                result = subprocess.run([str(binary), *arguments], env=env, cwd=home,
                                        capture_output=True, timeout=20)
                assert result.returncode == 0, (arguments, result.stderr.decode(errors="replace"))
                return json.loads(result.stdout), {"arguments": list(arguments),
                    "serialized_bytes": len(result.stdout), "estimated_tokens": (len(result.stdout) + 3) // 4,
                    "seconds": round(time.monotonic() - start, 6)}

            for focused in [False, True]:
                options = ["--focus", question["focus"]] if focused else []
                value, row = run("map", str(workspace), "--json", "--max-tokens",
                                 str(questions["map_estimated_budget"]), *options)
                paths = [module["path"] for module in value["modules"]]
                row.update(mode="focused_map" if focused else "global_map", selected_files=paths,
                           missing_files=sorted(set(question["required_files"]) - set(paths)),
                           fact_availability="not scored: maps are declaration summaries")
                case["rows"].append(row)
                packs = [("reviewed_files_pack", question["required_files"], "reviewer_required_files")] if focused else [
                    ("whole_subset_pack", [], "workspace")]
                if focused:
                    if paths:
                        packs.append(("focused_map_files_pack", paths, "focused_map_records"))
                    else:
                        case["map_guided_pack_unavailable"] = "Focused map returned no files; no whole-workspace fallback"
                for mode, selected, selection_source in packs:
                    options = []
                    for path in selected:
                        options.extend(["--include", path])
                    records, row = run("pack", str(workspace), "--format", "json", "--max-tokens",
                                       str(questions["pack_estimated_budget"]), *options)
                    score = assess_bundle(records, question)
                    row.update(mode=mode, selection_source=selection_source,
                               selected_files=[record["path"] for record in records], **score)
                    missing = set(score["missing_facts"])
                    retrieval_files = sorted({fact["file"] for fact in question["facts"] if fact["id"] in missing})
                    if retrieval_files:
                        retrieval_options = []
                        for path in retrieval_files:
                            retrieval_options.extend(["--include", path])
                        retrieved, followup = run("pack", str(workspace), "--format", "json", "--max-tokens",
                                                  str(questions["pack_estimated_budget"]), *retrieval_options)
                        followup["remaining_missing_facts"] = [fact for fact in assess_bundle(retrieved, question)["missing_facts"]
                                                               if fact in missing]
                        followup["selection_source"] = "reviewer_missing_fact_files"
                        row["followup"] = followup
                    row["total_bytes_with_followup"] = row["serialized_bytes"] + row.get("followup", {}).get("serialized_bytes", 0)
                    case["rows"].append(row)
            report["cases"].append(case)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps([{ "id": case["id"], "rows": [{"mode": row["mode"], "missing_files": row["missing_files"],
                      "missing_facts": row.get("missing_facts"), "bytes": row["serialized_bytes"]}
                     for row in case["rows"]]} for case in report["cases"]]))


if __name__ == "__main__":
    main()
