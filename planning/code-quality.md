# Code Quality Guidelines

Code quality standards and technical debt metrics for the Vibe Game Engine.

---

## Code Style Guidelines

### File Length
- **Target:** < 500 lines per file
- **Maximum:** 1000 lines (requires justification)
- **Action:** Split into submodules when files grow large

### Function Length
- **Target:** < 50 lines per function
- **Maximum:** 100 lines (requires justification)
- **Action:** Extract helper functions, use early returns

### Nesting Depth
- **Target:** <= 4 levels
- **Action:** Use early returns, extract to helper functions

```rust
// Before (6 levels deep)
if condition {
    if another {
        for item in items {
            if check {
                match value {
                    Some(v) => { /* depth 6 */ }
                }
            }
        }
    }
}

// After (3 levels)
if !condition || !another {
    return;
}
for item in items {
    let Some(v) = check_and_get(item) else { continue };
    process(v);
}
```

### Match Statement Organization
- Keep match arms short (< 5 lines)
- Extract complex logic to helper functions
- Group related patterns

### Error Handling
- Use `.expect("reason")` for programmer errors (should never happen)
- Use `Result<T, E>` for recoverable errors
- Use `thiserror` for custom error types
- Avoid bare `.unwrap()` in library code

```rust
// Bad
let value = something.unwrap();

// Good - with context
let value = something.expect("config file must exist after init");

// Good - propagate error
let value = something?;

// Good - provide default
let value = something.unwrap_or_default();
```

### Clone Reduction
- Prefer references where possible
- Use `Cow<str>` for strings that may or may not need cloning
- Transfer ownership instead of clone + use

---

## Current Metrics

Track these metrics to monitor code health:

| Metric | Current | Target |
|--------|---------|--------|
| Largest file (LOC) | ~1,400 | < 600 |
| Files > 1000 LOC | 6 | 0 |
| Files > 500 LOC | 14 | < 5 |
| Unwrap() (non-test) | ~25 | < 20 |

---

## Module Organization Patterns

### When to split a file into a module directory:

```
# Before: Single large file
src/
└── asset_browser.rs  (2000+ lines)

# After: Module directory
src/
└── asset_browser/
    ├── mod.rs        # Public API, re-exports
    ├── types.rs      # Data structures, enums
    ├── widget.rs     # Main widget implementation
    └── helpers.rs    # Utility functions
```

### Re-export pattern for API stability:

```rust
// In mod.rs - maintain public API
mod types;
mod widget;

pub use types::{AssetType, AssetEntry, AssetFilter};
pub use widget::AssetBrowser;
```

---

## Testing Guidelines

### Test Organization
- **Unit tests:** Inline with `#[cfg(test)] mod tests`
- **Integration tests:** In `tests/` directory (requires lib crate)
- **Doc tests:** In documentation comments

### Test Naming
```rust
#[test]
fn test_{function}_{scenario}_{expected}() {
    // test_parse_config_missing_field_returns_error
}
```

### Test Coverage Goals
- Core logic: > 80%
- Edge cases: Document and test
- Error paths: Test all error conditions

---

*Last Updated: January 2026*
