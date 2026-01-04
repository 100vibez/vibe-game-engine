# Code Health Metrics

Track these metrics to monitor code quality and technical debt.

---

## Current Metrics

| Metric | Current | Target |
|--------|---------|--------|
| Largest file (LOC) | ~1,400 | < 600 |
| Files > 1000 LOC | 6 | 0 |
| Files > 500 LOC | 14 | < 5 |
| Unwrap() (non-test) | ~25 | < 20 |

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
| Jan 2026 | ~1,400 | 14 | Baseline after TAA/Fog implementation |

---

*Last Updated: January 2026*
