# Export reports as CSV

Let people download any report as a **CSV file**, so they can keep
working in a spreadsheet. See the [report docs](https://example.com/reports).

## Requirements

- Add an *Export* button to the report toolbar
- Name the file `report-<date>.csv`
  - Dates use ISO 8601
- ~~Support XLSX~~ (later)

## Acceptance

1. [x] Columns match the on-screen order
2. [ ] Empty reports export the header row only

> Large reports should stream rather than build in memory.

```rust
fn export(report: &Report) -> Result<Csv, ExportError>
```
