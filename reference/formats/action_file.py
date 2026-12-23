"""The 11.15 action file, gate A half (design items 19a and 88): the second
implementation of `crates/tm-formats/src/action_file.rs`.

`read_action_file(value)` takes a parsed JSON value (from
`canonical_json.parse`, so the I-JSON rules already hold) and returns
`{"exported_at", "chain_head", "items"}`, each item `{"op", ...}`: a
`claim.review` item in full (`ref`, `revision`, `outcome`, `note` or
None), a `draft.promote` or `run.approve` item as its `op` alone (its shape
is gate B's). Every shape fault is `FormatError("E8103", ..., field)` with
`field` the JSON Pointer of the member, in the order the Rust side checks:
the file's members (absent ones first, in the order `actions`,
`exported_at`, `chain_head`, `items`, then the first unknown member in
canonical UTF-16 order), then each member's value in that order, then each
item in order (an object; `op` one of the three; for a review item its
members, then `ref`, `revision`, `outcome`, `note`).

Standard library only.
"""

import re

from canonical_json import FormatError

ACTIONS = 1
OPS = ("draft.promote", "run.approve", "claim.review")
HELD_BACK_OPS = ("draft.promote", "run.approve")
REVIEW_OUTCOMES = ("confirmed", "disputed", "question")
CLAIM_REF = re.compile(r"^(?:C[1-9][0-9]*|S[1-9][0-9]*\.[1-9][0-9]*)$")
EVENT_ID = re.compile(r"^sha256:[0-9a-f]{64}$")


def _ptr(base, token):
    """RFC 6901: append one reference token to a pointer."""
    return f"{base}/{str(token).replace('~', '~0').replace('/', '~1')}"


def _err(field, message):
    return FormatError("E8103", message, field)


def _utf16(name):
    return name.encode("utf-16-be")


def _object(value, at, what):
    if not isinstance(value, dict):
        raise _err(at, f"{what} must be an object")
    return value


def _keys(m, at, required, optional):
    for k in required:
        if k not in m:
            raise _err(_ptr(at, k), f"required member `{k}` is absent")
    extra = sorted((k for k in m if k not in required and k not in optional), key=_utf16)
    if extra:
        raise _err(_ptr(at, extra[0]), f"member `{extra[0]}` is not defined here")


def _string(m, key, at):
    v = m.get(key)
    if not isinstance(v, str):
        raise _err(_ptr(at, key), f"`{key}` must be a string")
    return v


def _choice(m, key, at, allowed):
    v = m.get(key)
    if not isinstance(v, str):
        raise _err(_ptr(at, key), f"`{key}` must be a string")
    if v not in allowed:
        raise _err(_ptr(at, key), f"`{key}` is {v!r}; expected one of {list(allowed)}")
    return v


def read_action_file(value):
    """Check the shape of a parsed action file (11.15, gate A half)."""
    m = _object(value, "", "an action file")
    _keys(m, "", ("actions", "exported_at", "chain_head", "items"), ())
    actions = m["actions"]
    # A JSON integer; bool is an int in Python and is not one here.
    if isinstance(actions, bool) or not isinstance(actions, int) or actions < 0:
        raise _err("/actions", "`actions` is an integer")
    if actions != ACTIONS:
        raise _err("/actions", f"unknown action file version {actions}")
    exported_at = _string(m, "exported_at", "")
    if exported_at == "":
        raise _err("/exported_at", "`exported_at` must not be empty")
    chain_head = _string(m, "chain_head", "")
    if not EVENT_ID.match(chain_head):
        raise _err("/chain_head", "`chain_head` is an event ID")
    items = m["items"]
    if not isinstance(items, list):
        raise _err("/items", "`items` is a list")
    return {
        "exported_at": exported_at,
        "chain_head": chain_head,
        "items": [_item(item, _ptr("/items", i)) for i, item in enumerate(items)],
    }


def _item(value, at):
    m = _object(value, at, "an item")
    op = _choice(m, "op", at, OPS)
    if op in HELD_BACK_OPS:
        return {"op": op}
    return _review(m, at)


def _review(m, at):
    _keys(m, at, ("op", "ref", "revision", "outcome"), ("note",))
    ref = _string(m, "ref", at)
    if not CLAIM_REF.match(ref):
        raise _err(_ptr(at, "ref"), "`ref` is a claim ref")
    revision = _string(m, "revision", at)
    if not EVENT_ID.match(revision):
        raise _err(_ptr(at, "revision"), "`revision` is an event ID")
    outcome = _choice(m, "outcome", at, REVIEW_OUTCOMES)
    note = m.get("note")
    if note is not None and not isinstance(note, str):
        raise _err(_ptr(at, "note"), "`note` is a string")
    return {"op": "claim.review", "ref": ref, "revision": revision, "outcome": outcome, "note": note}
