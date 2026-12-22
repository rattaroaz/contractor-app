use ca_doc_engine::{
    CadLoader, CraftCadLoader, CraftDocx, CraftPdf, CraftSpreadsheet, DocxWriter, PdfReader, PdfWriter, SheetData,
    SpreadsheetIo,
};

#[test]
fn p0_t12_pdf_docx_xlsx_csv_dxf_roundtrip() {
    let pdf = CraftPdf
        .write_table_page("Estimate", &[vec!["Item".into(), "100.00".into()]])
        .unwrap();
    assert_eq!(CraftPdf.page_count(&pdf).unwrap(), 1);
    let text = CraftPdf.extract_text(&pdf).unwrap();
    assert!(text.contains("Estimate"), "{text}");
    assert!(text.contains("Item"), "{text}");
    let raster = CraftPdf.rasterize_page(&pdf, 0, 72.0).unwrap();
    assert!(raster.width > 0 && raster.height > 0);

    let docx = CraftDocx.write_text("Hello contractor").unwrap();
    let back = CraftDocx.read_text(&docx).unwrap();
    assert!(back.contains("Hello contractor"), "{back}");

    let sheet = SheetData {
        name: "Prices".into(),
        rows: vec![vec!["Tea".into(), "2".into()]],
    };
    let xlsx = CraftSpreadsheet.write_xlsx(&sheet).unwrap();
    let read = CraftSpreadsheet.read_xlsx(&xlsx).unwrap();
    assert!(!read.rows.is_empty());
    let csv = CraftSpreadsheet.write_csv(&sheet).unwrap();
    let csv_back = CraftSpreadsheet.read_csv(&csv).unwrap();
    assert_eq!(csv_back.rows[0][0], "Tea");

    let dxf = b"0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nWALLS\n70\n0\n62\n1\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0.0\n20\n0.0\n11\n10.0\n21\n0.0\n0\nENDSEC\n0\nEOF\n";
    let drawing = CraftCadLoader.load_dxf(dxf).unwrap();
    assert!(drawing.layers.iter().any(|l| l == "WALLS"), "{drawing:?}");
    assert!(drawing.entities.iter().any(|e| e.kind == "LINE"), "{drawing:?}");
}
