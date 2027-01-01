use crate::components::states::ErrorState;
use crate::ui::{
    button::{Button, ButtonVariant},
    card::Card,
    field::Field,
    input::{Input, InputType},
    label::Label,
    spinner::Spinner,
    textarea::Textarea,
};
use crate::{Notice, Session, api};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use dioxus::prelude::*;
use icons::{Copy, KeyRound, RotateCcw, Upload};
use xrat_web::types::{NapsternetRequest, NapsternetResult};

#[component]
pub(crate) fn NapsternetTool() -> Element {
    let copy_feedback = crate::components::clipboard::use_copy_feedback();
    let Session(session) = use_context();
    let Notice(mut notice) = use_context();
    let mut input = use_signal(String::new);
    let mut filename = use_signal(String::new);
    let mut file_base64 = use_signal(|| None::<String>);
    let mut password = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut dragging = use_signal(|| false);
    let mut reading = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut result = use_signal(|| None::<NapsternetResult>);
    let result_id = use_hook(|| crate::hooks::use_random::use_random_id_for("napsternet-result"));

    let mut load_files = move |files: Vec<dioxus::html::FileData>| {
        if files.len() != 1 {
            error.set("Choose one NPVT/NPVS file at a time.".into());
            return;
        }
        let file = files.into_iter().next().unwrap();
        reading.set(true);
        error.set(String::new());
        spawn(async move {
            match file.read_bytes().await {
                Ok(bytes) => {
                    file_base64.set(Some(BASE64.encode(&bytes)));
                    filename.set(file.name());
                    input.set(String::new());
                    result.set(None);
                }
                Err(_) => error.set("Could not read this file.".into()),
            }
            reading.set(false);
        });
    };

    let valid = file_base64().is_some() || !input().trim().is_empty();
    rsx! {
        div { class: "tool-page grid grid-cols-[minmax(0,_1.15fr)_minmax(0,_1fr)] max-w-320 items-start mx-auto gap-7 [@media(width<=850px)]:grid-cols-[minmax(0,_1fr)] [@media(width<=850px)]:gap-2 [&_.error]:wrap-anywhere",
            Card { class: "tool-editor rounded-[9px] shadow-none border-[color:color-mix(in_srgb,_var(--border)_50%,_var(--panel))] p-5.5 narrow:pr-4 narrow:pb-4 narrow:pt-4 narrow:pl-4 [&_label]:text-[12px]",
                form {
                    onsubmit: move |event| {
                        event.prevent_default();
                        if busy() || reading() || !valid {
                            return;
                        }
                        let password_value = password().trim().to_string();
                        let name_value = name().trim().to_string();
                        let request = NapsternetRequest {
                            input: if file_base64().is_some() { String::new() } else { input().trim().to_string() },
                            content_base64: file_base64(),
                            filename: (!filename().is_empty()).then_some(filename()),
                            name: (!name_value.is_empty()).then_some(name_value),
                            password: (!password_value.is_empty()).then_some(password_value),
                        };
                        let csrf = session().map(|session| session.csrf_token).unwrap_or_default();
                        busy.set(true);
                        error.set(String::new());
                        result.set(None);
                        spawn(async move {
                            match api::post::<_, NapsternetResult>("tools/napsternet", &request, &csrf).await {
                                Ok(decoded) => {
                                    notice.set(Some(crate::Feedback::success(format!(
                                        "Decoded and imported {} configs.",
                                        decoded.imported_configs
                                    ))));
                                    result.set(Some(decoded));
                                    input.set(String::new());
                                    filename.set(String::new());
                                    file_base64.set(None);
                                    password.set(String::new());
                                    name.set(String::new());
                                }
                                Err(message) => error.set(message),
                            }
                            busy.set(false);
                        });
                    },
                    div { class: "tool-section-heading mb-5.5 [&_h2]:text-[16px] [&_h2]:font-semibold [&_h2]:m-0 [&_p]:mt-1.5 [&_p]:mb-0 [&_p]:max-w-[48ch] [&_p]:text-muted-foreground [&_p]:text-[12px] [&_p]:leading-[1.7] [&_p]:mx-0",
                        h2 { "Decode and import NPVT/NPVS" }
                        p { "Extract configurations from a NapsternetV file, pasted content, or a downloadable link, then import them immediately." }
                    }
                    div {
                        class: "import-dropzone relative rounded-xl border border-dashed bg-card p-4 text-center transition-colors mb-4",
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
                        Upload { class: "size-5 text-primary mx-auto mb-1.5" }
                        label { class: "block font-medium text-sm", r#for: "napsternet-file", "Drop an NPVT/NPVS file or browse" }
                        p { class: "text-xs text-muted-foreground mt-1", "The file is decoded on this XRAT host." }
                        input {
                            id: "napsternet-file",
                            r#type: "file",
                            accept: ".npvt,.npvs,.txt",
                            class: "absolute inset-0 w-full h-full opacity-0 cursor-pointer focus-visible:outline-offset-2",
                            aria_label: "Choose NPVT or NPVS file",
                            disabled: busy() || reading(),
                            onchange: move |event: FormEvent| load_files(event.files()),
                        }
                    }
                    if reading() {
                        p { role: "status", class: "text-xs text-muted-foreground", "Reading file…" }
                    } else if !filename().is_empty() {
                        p { role: "status", class: "text-xs text-muted-foreground break-all", "Loaded {filename()}" }
                    }
                    Field {
                        Label { html_for: "napsternet-input", "Link or encoded content" }
                        Textarea {
                            id: "napsternet-input",
                            class: "tool-text-input min-h-30 max-h-[35dvh] resize-y font-mono text-[12px] leading-[1.7]",
                            rows: 6,
                            disabled: busy(),
                            value: input(),
                            placeholder: "https://example.com/file.npvs or paste file content…",
                            oninput: move |event: FormEvent| {
                                input.set(event.value());
                                filename.set(String::new());
                                file_base64.set(None);
                            },
                        }
                        p { class: "tool-input-help text-muted-foreground text-[11px] leading-[1.65] mt-1.5 mb-0 mx-0",
                            "HTTP(S) links are downloaded by the XRAT server before decoding."
                        }
                    }
                    div { class: "grid grid-cols-2 gap-4 mt-4.5 [@media(width<=500px)]:grid-cols-1",
                        Field {
                            Label { html_for: "napsternet-name", "Name (optional)" }
                            Input {
                                id: "napsternet-name",
                                value: name(),
                                disabled: busy(),
                                placeholder: "Imported source name",
                                oninput: move |event: FormEvent| name.set(event.value()),
                            }
                        }
                        Field {
                            Label { html_for: "napsternet-password", "Password (optional)" }
                            Input {
                                id: "napsternet-password",
                                r#type: InputType::Password,
                                value: password(),
                                disabled: busy(),
                                oninput: move |event: FormEvent| password.set(event.value()),
                            }
                        }
                    }
                    p { class: "text-muted-foreground text-[11px] leading-[1.65] mt-2 mb-0 mx-0",
                        "The password is used only for this request and is not stored."
                    }
                    div { class: "tool-actions flex items-center flex-wrap mt-6 pt-4 border-t border-solid border-t-[color:color-mix(in_srgb,_var(--border)_35%,_transparent)] gap-[7px]",
                        Button { button_type: "submit", disabled: busy() || reading() || !valid,
                            if busy() {
                                Spinner {}
                            } else {
                                KeyRound {}
                            }
                            if busy() { "Importing…" } else { "Decode & import" }
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            disabled: busy() || (input().is_empty() && filename().is_empty() && password().is_empty() && name().is_empty()),
                            onclick: move |_| {
                                input.set(String::new());
                                filename.set(String::new());
                                file_base64.set(None);
                                password.set(String::new());
                                name.set(String::new());
                                result.set(None);
                                error.set(String::new());
                            },
                            RotateCcw {}
                            "Clear"
                        }
                    }
                }
            }
            section {
                class: "tool-results min-w-0 py-4.5 px-0 [@media(width<=850px)]:pr-1 [@media(width<=850px)]:pl-1",
                aria_label: "Tool result",
                aria_live: "polite",
                div { class: "tool-result-heading [&_h2]:text-[16px] [&_h2]:font-semibold [&_h2]:m-0 flex items-center justify-between mb-4.5 gap-3",
                    h2 { "Result" }
                }
                if !error().is_empty() {
                    ErrorState { message: error() }
                }
                if let Some(current) = result() {
                    p { class: "text-sm text-muted-foreground mt-0 mb-3",
                        "Imported {current.imported_configs} configs from {current.links.len()} decoded links ({current.total_configs} total in catalog)."
                    }
                    if let Some(message) = current.creator_message.as_deref().filter(|message| !message.is_empty()) {
                        p { class: "text-sm whitespace-pre-wrap mb-3", "Creator message: {message}" }
                    }
                    pre {
                        id: result_id.clone(),
                        class: "tool-output max-h-[45dvh] overflow-auto wrap-anywhere whitespace-pre-wrap rounded-[6px] bg-accent text-[12px] leading-[1.85] tabular-nums p-4",
                        tabindex: "0",
                        {current.links.join("\n")}
                    }
                    if !current.raw_blocks.is_empty() {
                        p { class: "text-xs text-muted-foreground mt-4 mb-2", "Decoded blocks without importable links" }
                        pre {
                            class: "tool-output max-h-60 overflow-auto wrap-anywhere whitespace-pre-wrap rounded-[6px] bg-accent text-[12px] leading-[1.85] p-4",
                            tabindex: "0",
                            {current.raw_blocks.join("\n\n")}
                        }
                    }
                    div { class: "tool-result-actions flex items-center justify-end mt-3.5 gap-2.5",
                        button {
                            r#type: "button",
                            class: concat!(
                                "console-copy inline-flex h-7.5 text-[12px] font-medium items-center border border-solid ",
                                "border-border rounded-[0.4rem] bg-transparent cursor-pointer text-muted-foreground ",
                                "border-transparent py-0 px-[0.6rem] gap-[0.4rem] [&_svg]:size-4 [&:hover]:text-foreground ",
                                "[&:hover]:bg-accent [&:disabled]:opacity-40 [&:disabled]:cursor-default",
                            ),
                            onclick: {
                                let result_id = result_id.clone();
                                move |event| copy_feedback.copy_target(&result_id, event)
                            },
                            Copy {}
                            span { {copy_feedback.label("Copy links")} }
                        }
                    }
                } else if busy() {
                    div { class: "tool-result rounded-[7px] border border-border bg-muted/20 p-4 grid gap-3 min-h-52",
                        for line in 0..6 {
                            div { key: "{line}",
                                crate::ui::skeleton::Skeleton { class: match line % 3 { 0 => "h-3 w-3/4", 1 => "h-3 w-full", _ => "h-3 w-2/3" } }
                            }
                        }
                    }
                } else if error().is_empty() {
                    div {
                        class: concat!(
                            "tool-result-empty text-muted-foreground py-9.5 px-3 [@media(width<=850px)]:pr-2 ",
                            "[@media(width<=850px)]:pb-5 [@media(width<=850px)]:pt-5 [@media(width<=850px)]:pl-2 ",
                            "[&_>_svg]:w-[25px] [&_>_svg]:h-[25px] [&_>_svg]:opacity-65 [&_>_svg]:mb-4 [&_p]:text-[14px] ",
                            "[&_p]:font-medium [&_p]:text-foreground [&_p]:mt-0 [&_p]:mb-[7px] [&_p]:mx-0 [&_span]:block ",
                            "[&_span]:max-w-[39ch] [&_span]:text-[12px] [&_span]:leading-[1.8]",
                        ),
                        KeyRound {}
                        p { "Unlock NapsternetV configs" }
                        span { "Upload an NPVT/NPVS file, paste content or a downloadable link, and the decoded configs will be imported into Configs." }
                    }
                }
            }
        }
    }
}
