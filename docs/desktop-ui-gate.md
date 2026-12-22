# Desktop UI gate checklist

Used by every UI PR (P1-63).

1. Launch the compiled desktop binary at `1024×768`, `1280×800`, and `1400×900`.
2. Capture light and dark themes, plus hover and focus states.
3. Record fit-scale (must be 1), overflow count (must be 0), and Section 3.7 measurements.
4. Exercise the configured UI scale from Settings.
5. Confirm horizontal scrollbars are solid and visible when a grid overflows.
6. Confirm print/PDF output when a document screen is in scope.
7. Run the smoke scenario 3 times; measurements must be identical.
8. Keep screenshots and measurement JSON outside git.
