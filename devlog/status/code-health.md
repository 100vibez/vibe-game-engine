# Code Health Metrics

Track these metrics to monitor code quality and technical debt.

---

## Current Metrics

| Metric | Current | Target |
|--------|---------|--------|
| Largest file (LOC) | ~1,600 | < 600 |
| Files > 2000 LOC | 0 | 0 |
| Files > 1000 LOC | ~16 | 0 |
| Files > 500 LOC | ~30 | < 5 |
| Unwrap() (non-test) | ~25 | < 20 |

**Phase 1 Refactoring Complete:** Split 6 modules (>2000 LOC) into 40 focused files.

---

## How to Check

```bash
# Find largest files
find crates -name "*.rs" -exec wc -l {} \; | sort -rn | head -20

# Count unwraps in non-test code
grep -r "\.unwrap()" crates --include="*.rs" | grep -v "#\[test\]" | grep -v "mod tests" | wc -l
```

---

## History

| Date | Largest File | Files > 500 | Notes |
|------|-------------|-------------|-------|
| Jan 2026 | ~1,600 | ~30 | After Phase 1 refactoring (6 modules → 40 files) |
| Jan 2026 | ~2,647 | 20+ | Baseline after TAA/Fog implementation |

---

*Last Updated: January 2026*
