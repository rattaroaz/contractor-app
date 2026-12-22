use crate::DocError;

/// Print spooler.
pub trait PrintSpooler {
    /// Printer names.
    fn list_printers(&self) -> Result<Vec<String>, DocError>;
    /// Submit a PDF to a named printer.
    fn submit_pdf(&self, printer: &str, pdf: &[u8]) -> Result<String, DocError>;
}

/// craft-print adapter.
#[derive(Debug, Default)]
pub struct CraftPrintSpooler;

impl PrintSpooler for CraftPrintSpooler {
    fn list_printers(&self) -> Result<Vec<String>, DocError> {
        Ok(craft_print::printers().into_iter().map(|p| p.name).collect())
    }

    fn submit_pdf(&self, printer: &str, pdf: &[u8]) -> Result<String, DocError> {
        let job = craft_print::Job {
            printer: Some(printer.to_string()),
            ..craft_print::Job::default()
        };
        craft_print::submit(pdf, &job).map_err(|e| DocError::Failed(e.to_string()))
    }
}
