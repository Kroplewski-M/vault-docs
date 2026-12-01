use leptos::{ev, portal::Portal, prelude::*};

use crate::components::svg::cross::CrossIcon;

#[component]
pub fn Modal(open: RwSignal<bool>, children: ChildrenFn) -> impl IntoView {
    let handle = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" && open.get_untracked() {
            open.set(false);
        }
    });
    on_cleanup(move || handle.remove());
    let children = StoredValue::new(children);
    view! {
        <Show when=move || open.get()>
            <Portal>
                <div
                    class="modal-backdrop"
                    on:click=move |e| {
                        if e.target() == e.current_target() {
                            open.set(false)
                        }
                    }
                >
                    <div class="modal">
                        <button class="modal-close" on:click=move |_| open.set(false)>
                            <CrossIcon />
                        </button>
                        <div class="modal-body">{move || children.with_value(|c| c())}</div>
                    </div>
                </div>
            </Portal>
        </Show>
    }
}
