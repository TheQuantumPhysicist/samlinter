# INVARIANTS

- Invariants are what the system must be; RULES.md is how to work. A change that breaks
  an invariant is wrong even if it compiles and every test passes.
- Each invariant has an ID (`INV-<section>-<number>`). Adding one needs no ceremony;
  removing or rewording one needs the project owner's explicit decision, recorded on site.
- A reviewer re-raising a settled invariant question without new evidence is not a finding.

## INV-1-1: Only what clippy cannot enforce

- samlinter exists for code rules clippy cannot enforce.
- A rule ships only when no clippy lint, with its configuration, enforces the same clause
  for the target workspaces as they actually run clippy: their real flags and configs,
  not an idealized setup.
- Proof duty: a rule proposal names the clippy coverage it checked, either the lint that
  exists or the argument that none can express the shape.
- If clippy grows the enforcement later, the samlinter rule is removed; a duplicate is a
  defect even if it compiles and passes tests (RULES.md).
- Refused here because clippy covers them: `as` casts (`clippy::as_conversions`),
  `.unwrap()` in production (`clippy::unwrap_used` with `allow-unwrap-in-tests`),
  `#[allow]` attributes (`clippy::allow_attributes`).
- Shipped here because clippy cannot reach them: fallback saturation
  (`try_from(..).unwrap_or(saturated)`), hand-written variant-to-name match tables,
  arrays naming every variant of an enum, and the symbol bans (`matches!`, strum
  `EnumIs`, clock reads, `regex`, direct RNG) whose enforcement needs `clippy.toml`
  `disallowed-*` tables the target workspaces' two-pass clippy setup cannot share.