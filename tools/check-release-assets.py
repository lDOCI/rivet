"""Model the clients still in use before making a draft public."""
import json
import sys


def check(release, tag):
    current = "rivet-ff.zip"
    legacy = "rivet-ad5m.zip"
    expected = legacy if tag == "v0.1.22-alpha" else current
    assets = release["assets"]
    names = [a["name"] for a in assets]
    if not release["draft"] or release["tag_name"] != tag or not names:
        raise ValueError("Missing or unexpected draft")
    if any(a["state"] != "uploaded" for a in assets):
        raise ValueError("Incomplete upload")
    # KlipperMod and both rollback paths take the first entry. Z-Mod uses
    # the configured filename when present, including on skipped updates.
    for configured in (None, legacy, current):
        selected = configured if configured in names else names[0]
        if selected != expected:
            raise ValueError(f"{configured} would download {selected}, expected {expected}")
    if "rivet-ad5x.zip" in names or names.count(expected) != 1:
        raise ValueError("Unexpected printer packages")


if __name__ == "__main__":
    check(json.load(sys.stdin), sys.argv[1])
