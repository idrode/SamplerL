//! Los colores de sintaxis del editor: pone al día la caché de lo leído y
//! pinta las líneas a la vista (ver `crate::syntax`).

use std::panic::{self, AssertUnwindSafe};

use ratatui::buffer::Buffer;

use super::App;
use crate::syntax::{Above, SyntaxTheme, TextView};

/// Líneas de más que se leen por debajo de las que se ven (para que
/// desplazar un poco no tenga que leer nada).
pub(crate) const MARGIN: usize = 16;

impl App {
    /// Lee lo que haga falta y pinta los colores de sintaxis. Si algo entra
    /// en pánico, el editor sigue sin colores de sintaxis el resto de la
    /// sesión (y nada más).
    pub(crate) fn paint_syntax(
        &mut self,
        buf: &mut Buffer,
        view: &TextView,
        above: &Above,
        theme: &SyntaxTheme,
    ) {
        if self.syntax.broken.is_some() {
            return;
        }
        let lines = self.editor.lines();
        let cache = &mut self.syntax;
        let want = view.top..view.top + view.area.height as usize + MARGIN;
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            cache.update(lines, want);
            crate::syntax::paint(buf, view, lines, cache, above, theme);
        }));
        if let Err(payload) = result {
            let text = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "pánico".into());
            self.syntax.broken = Some(text);
        }
    }
}
