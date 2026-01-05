# Code Health Metrics

Track these metrics to monitor code quality and technical debt.

---

## Current Metrics (After Phase 1 Refactoring)

| Metric | Before | Current | Target |
|--------|--------|---------|--------|
| Largest file (LOC) | 2,647 | 1,600 | < 600 |
| Files > 2000 LOC | 6 | 0 | 0 |
| Files > 1000 LOC | 20 | 16 | 0 |
| Files > 500 LOC | ~60 | ~60 | < 5 |

### Top 10 Largest Files (Current)

| File | LOC | Status |
|------|-----|--------|
| dock_container.rs | 1,600 | Phase 2 candidate |
| gizmo.rs | 1,444 | Phase 2 (A3) |
| post_process.rs | 1,297 | Phase 2 (B3) |
| console.rs | 1,295 | Phase 2 (A4) |
| ssr.rs | 1,284 | Phase 3 (B4) |
| list_view.rs | 1,206 | Phase 2 (C2) |
| ssao.rs | 1,169 | Phase 3 (B5) |
| panel_sync.rs | 1,162 | Phase 2 (A5) |
| tab_control.rs | 1,154 | Phase 3 (C3) |
| graph/pass.rs | 1,113 | Phase 2 (B6) |

---

## How to Check

```bash
# Find largest files
find crates -name "*.rs" -exec wc -l {} \; | sort -rn | head -20

# Count files over threshold
find crates -name "*.rs" -exec wc -l {} \; | awk '$1 > 1000' | wc -l

# Count unwraps in non-test code
grep -r "\.unwrap()" crates --include="*.rs" | grep -v "#\[test\]" | grep -v "mod tests" | wc -l
```

---

## History

| Date | Largest File | Files > 1000 | Notes |
|------|-------------|--------------|-------|
| Jan 2026 (early) | 2,647 | 20 | Baseline before refactoring |
| Jan 5, 2026 | 1,600 | 16 | Phase 1 refactoring complete |

### Phase 1 Refactoring Results

Eliminated all files > 2000 LOC by splitting:
- `app/mod.rs` (2,647) → 8 files
- `asset_browser/browser.rs` (2,535) → 7 files
- `taa.rs` (2,322) → 6 files
- `menu.rs` (2,231) → 7 files
- `auto_render.rs` (2,120) → 7 files
- `pbr_pipeline.rs` (2,094) → 5 files

---

*Last Updated: January 5, 2026*
