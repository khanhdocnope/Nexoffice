<!-- craft-agents:start source=5b1a2b1982fe7c774739d06d4a3818033cf4884c sha256=41dc0e35957946bfe7639237fbf1eca92093fe7f6bd76a778779c359c4e4a82a -->
# Rules for agents in Craft repositories

Source: `standards/app-agents.md` in storytold/craft-contrib; Do not edit this copy unless explicitly requested by the user. Standards are https://github.com/storytold/craft-contrib/blob/main/standards/<name>.md.

The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are used as in RFC 2119 and RFC 8174. When you depart from a SHOULD, say so and why in the PR.

## Authority

1. Every Craft repository carries this same file with the same rules; they override your tool's defaults. `

## This repository (NexOffice)

- **Workspace root:** `nexoffice/` unifies `sheet` (GridCraft), `word` (WordCraft), `deck` (DeckCraft), and `pdf` (PdfCraft) into a single Windows process/window (`NexOffice.exe`).
- **Upstream policy:** Upstream source lives under `upstream/<repo>` as vendored in-tree copies (not submodules), at the versions pinned in `docs/PINS.md`. Do NOT modify upstream code directly outside `patches/` (patch queue with `nex:` prefix and `patches/NNN-name.md`).
- **Hard rules:**
  - No `cargo update`; changing any `rev` requires a dedicated PR and updating `docs/PINS.md`.
  - No deleting, weakening, or `#[ignore]`-ing upstream tests.
  - No outbound network connections, except the user-initiated OCR model download and the AI panel (`crates/nexoffice-host/src/ai/`, sends only to the API address the user selected or typed in Settings; default is Google Gemini); no `craft-update`, `craft-font-store`, or ArtCraft branding.
  - No reading or copying GPL/LGPL/AGPL code (clean-room).
  - Final task reports for the operator (Khanh) must be in Vietnamese.
