use crate::api::actions::run;
use crate::ui::button::ButtonVariant;
use crate::ui::dialog::{
    Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
};
use crate::ui::field::Field;
use crate::ui::icon_button::IconButton;
use crate::ui::input::{Input, InputType};
use crate::ui::label::Label;
use crate::ui::textarea::Textarea;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use dioxus::prelude::*;
use xrat_web::types::Action;

#[derive(Clone, Copy)]
pub struct ImportState {
    pub input: Signal<String>,
    pub importing: Signal<bool>,
}

#[component]
pub fn ImportController(section: String) -> Element {
    let state = use_context::<ImportState>();
    let mut input = state.input;
    let mut importing = state.importing;
    let mut name = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut dragging = use_signal(|| false);
    let mut file_name = use_signal(String::new);
    let mut file_base64 = use_signal(|| None::<String>);
    let mut file_error = use_signal(String::new);
    let mut reading = use_signal(|| false);
    let mut load_files = move |files: Vec<dioxus::html::FileData>| {
        if files.len() != 1 {
            file_error.set("Choose one file at a time.".into());
            return;
        }
        let file = files.into_iter().next().unwrap();
        reading.set(true);
        file_error.set(String::new());
        spawn(async move {
            match file.read_bytes().await {
                Ok(bytes) => {
                    let filename = file.name();
                    if let Ok(text) = std::str::from_utf8(&bytes) {
                        input.set(text.to_string());
                        file_base64.set(None);
                    } else {
                        input.set(String::new());
                        file_base64.set(Some(STANDARD.encode(&bytes)));
                    }
                    file_name.set(filename);
                }
                Err(_) => file_error.set(
                    "Could not read this file. Choose a configuration or NPVT/NPVS file, or paste its contents.".into(),
                ),
            }
            reading.set(false);
        });
    };
    crate::hooks::use_import_paste::use_import_paste(input, importing);
    let file_loaded = !file_name().is_empty();
    let has_content = file_base64().is_some() || !input().trim().is_empty();
    rsx! {
        if importing() {
            Dialog {
                DialogContent {
                    initial_open: true,
                    on_close: move |_| importing.set(false),
                    class: "import-dialog w-[min(36rem,calc(100%-2rem))] flex flex-col gap-5 mobile:p-5",
                    DialogHeader { class: "text-left pr-5",
                        DialogTitle {
                            if section == "Subscriptions" {
                                "Add subscription"
                            } else {
                                "Import configurations"
                            }
                        }
                        DialogDescription {
                            if section == "Subscriptions" {
                                "Paste a subscription URL or load its contents from a file."
                            } else {
                                "Paste configuration links or a subscription URL, or import a text, NPVT, or NPVS file."
                            }
                        }
                    }
                    Field {
                        Label { html_for: "import-name", "Name (optional)" }
                        Input {
                            id: "import-name",
                            value: name(),
                            oninput: move |e: FormEvent| name.set(e.value()),
                        }
                    }
                    div {
                        class: "import-dropzone relative rounded-xl border border-dashed bg-card p-5 text-center transition-colors",
                        "data-dragging": dragging().to_string(),
                        ondragover: move |event: DragEvent| {
                            event.prevent_default();
                            event.data_transfer().set_drop_effect("copy");
                            dragging.set(true);
                        },
                        ondragleave: move |_| dragging.set(false),
                        ondrop: move |event: DragEvent| {
                            event.prevent_default();
                            dragging.set(false);
                            load_files(event.data_transfer().files());
                        },
                        icons::Upload { class: "size-6 text-primary mx-auto mb-2" }
                        label { class: "block font-medium text-sm", r#for: "import-file", "Drop a file or browse" }
                        p { class: "text-xs text-muted-foreground mt-1", "Your file is read locally before importing." }
                        input {
                            id: "import-file",
                            r#type: "file",
                            class: "absolute inset-0 w-full h-full opacity-0 cursor-pointer focus-visible:outline-offset-2",
                            aria_label: "Choose configuration file",
                            disabled: reading(),
                            onchange: move |event: FormEvent| load_files(event.files()),
                        }
                    }
                    if reading() {
                        p { role: "status", class: "text-xs text-muted-foreground", "Reading file…" }
                    } else if file_loaded {
                        p { role: "status", class: "text-xs text-muted-foreground break-all", "Loaded {file_name()}" }
                    }
                    if !file_error().is_empty() {
                        p { role: "alert", class: "text-sm text-destructive", "{file_error}" }
                    }
                    Field {
                        Label { html_for: "import-input",
                            if section == "Subscriptions" {
                                "Subscription URL or content"
                            } else {
                                "URL or configuration content"
                            }
                        }
                        Textarea {
                            id: "import-input",
                            rows: 7,
                            class: "min-h-36 max-h-64 font-mono text-xs resize-y",
                            value: input(),
                            oninput: move |e: FormEvent| {
                                input.set(e.value());
                                file_base64.set(None);
                                file_name.set(String::new());
                            },
                        }
                    }
                    Field {
                        Label { html_for: "import-password", "Password (optional)" }
                        Input {
                            id: "import-password",
                            r#type: InputType::Password,
                            value: password(),
                            oninput: move |e: FormEvent| password.set(e.value()),
                        }
                        p { class: "text-xs text-muted-foreground mt-1", "Used only to decode a protected NPVT/NPVS input and not stored." }
                    }
                    DialogFooter { class: "flex-row justify-end border-t pt-4 gap-2",
                        IconButton {
                            label: "Cancel",
                            variant: ButtonVariant::Outline,
                            onclick: move |_| importing.set(false),
                            icons::X {}
                        }
                        IconButton {
                            label: if section == "Subscriptions" { "Add subscription" } else { "Import configurations" },
                            disabled: reading() || !has_content,
                            onclick: move |_| {
                                let password_value = password().trim().to_string();
                                let password_value = (!password_value.is_empty()).then_some(password_value);
                                let filename = file_name();
                                let filename = (!filename.is_empty()).then_some(filename);
                                let base64 = file_base64();
                                run(Action::Import {
                                    input: if base64.is_some() { String::new() } else { input() },
                                    name: (!name().is_empty()).then_some(name()),
                                    password: password_value,
                                    filename,
                                    content_base64: base64,
                                });
                                input.set(String::new());
                                name.set(String::new());
                                password.set(String::new());
                                file_name.set(String::new());
                                file_base64.set(None);
                                importing.set(false);
                            },
                            icons::Plus {}
                        }
                    }
                }
            }
        }
    }
}
