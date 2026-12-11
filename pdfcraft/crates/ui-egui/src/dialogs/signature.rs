//! The signature pad and the lock question, both shown on the dialog host.

use craft::review::ui::signature::{DrawPad, ScanEvent, SignaturePadDialog, SignaturePadResult};
use craft::ui::buttons::Button;
use craft::ui::choice::Segmented;
use craft::ui::contract::Entry;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::dialog::{Dialog, DialogId, DialogStack, StackDialog, dialog_id};
use craft::ui::layout_components::Row;
use craft::ui::sections::{DialogRole, FooterButton};
use craft::review::{SavedSignature, SignatureDraft, SignatureTab};
use craft::ui::dialog::{DialogResult, PromptAnswer, PromptChoice, StandardPrompt};

use crate::PdfCraftApp;
use crate::editing::PendingLock;
use crate::fill_sign::FillTool;
// PLAN: `fill_sign::scan` must be `pub(crate) mod scan` (pdf-forms-w5 owns `fill_sign.rs`).
use crate::fill_sign::scan;

/// Opens the signature pad (initials, else the signature), filled from the saved slot when there is one. The draft
/// holds a copy, so Cancel leaves the slot alone. `editing` makes the title say Change.
pub(crate) fn open(app: &mut PdfCraftApp, initials: bool, editing: bool) {
    let mut draft = SignatureDraft::new(initials, &app.comment_prefs.author);
    let saved = if initials { app.initials.as_ref() } else { app.signature.as_ref() };
    match saved {
        Some(SavedSignature::Typed(text)) => {
            draft.tab = SignatureTab::Type;
            draft.text = text.clone();
        }
        Some(SavedSignature::Drawn(strokes)) => {
            draft.tab = SignatureTab::Draw;
            draft.strokes = strokes.clone();
        }
        Some(SavedSignature::Image(image)) => {
            draft.tab = SignatureTab::Image;
            draft.image = Some(image.clone());
        }
        None => {}
    }
    draft.editing = editing;
    let tab = scan::tab(app.host.clone(), app.wake.clone());
    if app.feder.phone {
        // Feder auf dem Handy: nur Zeichnen und Bild (Foto der Unterschrift), kein Tippen.
        if draft.tab != SignatureTab::Scan && draft.tab != SignatureTab::Draw {
            draft.tab = SignatureTab::Draw;
        }
        let smooth = draft.strokes.len();
        crate::dialogs::host::open(app, PhoneSignatureDialog { draft, scan: Box::new(tab), open: true, smooth });
        return;
    }
    // PLAN: assumed `dialogs::host::open<D: StackDialog>(app: &mut PdfCraftApp, dialog: D) -> DialogId` (pdf-hub-w2).
    crate::dialogs::host::open(app, SignaturePadDialog::new(draft).scan(tab));
}

/// Die Unterschrift-Fläche auf dem Handy: zwei Reiter, Zeichnen und Bild.
pub(crate) struct PhoneSignatureDialog {
    draft: SignatureDraft,
    scan: Box<dyn FnMut(&mut egui::Ui, &mut SignatureDraft, ScanEvent) + Send>,
    open: bool,
    /// So viele Striche sind schon geglättet.
    smooth: usize,
}

/// Glättet einen fertigen Strich: der Finger liefert nur einen Punkt pro Bild, die geraden Stücke dazwischen
/// wirken eckig. Eine Catmull-Rom-Kurve legt durch dieselben Punkte einen runden Strich.
fn smooth_stroke(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let mut out = vec![points[0]];
    for i in 0..points.len() as isize - 1 {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let dist = ((p2[0] - p1[0]).powi(2) + (p2[1] - p1[1]).powi(2)).sqrt();
        let n = ((dist / 0.006).ceil() as usize).clamp(1, 16);
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let (t2, t3) = (t * t, t * t * t);
            let c = |a: usize| {
                0.5 * (2.0 * p1[a] + (p2[a] - p0[a]) * t + (2.0 * p0[a] - 5.0 * p1[a] + 4.0 * p2[a] - p3[a]) * t2
                    + (3.0 * p1[a] - p0[a] - 3.0 * p2[a] + p3[a]) * t3)
            };
            out.push([c(0).clamp(0.0, 1.0), c(1).clamp(0.0, 1.0)]);
        }
    }
    out
}

impl StackDialog for PhoneSignatureDialog {
    type Result = (SavedSignature, bool);

    fn id(&self) -> DialogId {
        dialog_id("signature-pad-phone")
    }

    fn show(&mut self, ui: &mut egui::Ui, _: &DialogStack) -> Option<DialogResult<Self::Result>> {
        let what = if self.draft.initials { "Initialen" } else { "Unterschrift" };
        let title = if self.draft.editing { format!("{what} ändern") } else { format!("{what} erstellen") };
        let buttons = vec![
            FooterButton::new("Übernehmen".to_string(), DialogRole::Accept).enabled(self.draft.ready()),
            FooterButton::new("Abbrechen".to_string(), DialogRole::Cancel),
        ];
        let PhoneSignatureDialog { draft, scan, open, smooth } = self;
        let shown = Dialog::new(title.clone()).opened(Bind::bound(open)).buttons(buttons).show(ui, |ui, _| {
            let tabs = vec![Entry::new(SignatureTab::Draw, "Zeichnen".to_string()), Entry::new(SignatureTab::Scan, "Bild".to_string())];
            Segmented::new(title.clone(), Bind::bound(&mut draft.tab), &tabs).show(ui);
            match draft.tab {
                SignatureTab::Scan => scan(ui, draft, ScanEvent::Show(None)),
                _ => {
                    draft.tab = SignatureTab::Draw;
                    DrawPad::new("Zeichnen".to_string(), Bind::bound(&mut draft.strokes)).show(ui);
                    // Sobald der Finger oben ist, die neuen Striche glätten.
                    *smooth = (*smooth).min(draft.strokes.len());
                    if !ui.input(|i| i.pointer.any_down()) && *smooth < draft.strokes.len() {
                        for stroke in &mut draft.strokes[*smooth..] {
                            *stroke = smooth_stroke(stroke);
                        }
                        *smooth = draft.strokes.len();
                    }
                }
            }
            Row::new().show(ui, |ui, _| {
                if draft.tab == SignatureTab::Draw && clicked(&Button::new("Rückgängig".to_string()).enabled(!draft.strokes.is_empty()).show(ui)) {
                    draft.undo_stroke();
                }
                if clicked(&Button::new("Löschen".to_string()).show(ui)) {
                    draft.clear();
                    scan(ui, draft, ScanEvent::Clear);
                }
            });
        });
        match shown.output.picked {
            Some(0) => {
                let saved = self.draft.saved()?;
                Some(DialogResult::Ok((saved, self.draft.initials)))
            }
            _ if shown.output.closed.is_some() => Some(DialogResult::Cancel),
            _ => None,
        }
    }

    fn confirm(&mut self, _: &egui::Context) -> Option<Self::Result> {
        self.draft.saved().map(|signature| (signature, self.draft.initials))
    }

    fn cancelled(&mut self, ctx: &egui::Context) {
        let _ = ctx;
    }
}

/// The pad's answer: Apply stores the slot and selects its Fill & Sign tool; Cancel changes nothing.
pub(crate) fn finish(app: &mut PdfCraftApp, result: DialogResult<SignaturePadResult>) {
    let DialogResult::Ok(done) = result else { return };
    apply(app, done.signature, done.initials);
}

/// Das Ergebnis der Handy-Fläche.
pub(crate) fn finish_phone(app: &mut PdfCraftApp, result: DialogResult<(SavedSignature, bool)>) {
    let DialogResult::Ok((signature, initials)) = result else { return };
    apply(app, signature, initials);
}

fn apply(app: &mut PdfCraftApp, signature: SavedSignature, initials: bool) {
    let tool = if initials {
        app.initials = Some(signature);
        FillTool::Initials
    } else {
        app.signature = Some(signature);
        FillTool::Signature
    };
    app.fill_tool = tool;
    app.quick_tool = crate::QuickTool::Fill(tool);
}

/// Asks whether to lock the placed signatures into the page before the save `pending` holds. The save waits in
/// `pending_lock` until [`finish_lock`] answers.
pub(crate) fn ask_lock(app: &mut PdfCraftApp, pending: PendingLock) {
    let id = pending.id;
    app.pending_lock = Some(pending);
    let prompt = StandardPrompt::custom(
        tl!("A placed signature is a comment until it is locked: anyone with a PDF editor can move or remove it. Locking makes your Fill & Sign text, marks and signatures part of the page.")
            .to_string(),
    )
    .title(tl!("Lock your signature into the page?").to_string())
    .icon(craft::behavior::IconId::new("lock"))
    .button(PromptChoice::Proceed, tl!("Lock and save").to_string())
    .button(PromptChoice::Alternate, tl!("Keep editable").to_string())
    .button(PromptChoice::Cancel, tl!("Cancel").to_string())
    // Production's order: Keep editable between Cancel and Lock and save.
    .alternate_role(craft::ui::sections::DialogRole::Alternative)
    .dont_show_again()
    .tag(id)
    .instance("lock-signatures");
    app.prompts.lock_signatures = Some(crate::dialogs::host::open(app, prompt));
}

/// The lock question's answer. Lock and Keep editable save as asked, and the box remembers the choice; Cancel drops
/// the save.
pub(crate) fn finish_lock(ctx: &egui::Context, app: &mut PdfCraftApp, answer: PromptAnswer) {
    match answer.choice {
        PromptChoice::Proceed => app.answer_lock_signatures(ctx, true, answer.skip),
        PromptChoice::Alternate => app.answer_lock_signatures(ctx, false, answer.skip),
        _ => app.pending_lock = None,
    }
}
