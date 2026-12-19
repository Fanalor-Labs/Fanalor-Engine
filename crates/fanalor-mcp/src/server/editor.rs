//! The tools that drive a running editor — its open scene, play mode,
//! undo history and viewport — through the bridge.

mod args;
mod view;

use fanalor_bridge::{Command, DragPoint};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router, ErrorData};

pub use args::*;

use super::{answer, FanalorMcp};
use crate::tools::{editor, ToolError, ToolResult};

impl FanalorMcp {
    /// `command` to the editor, off the async runtime.
    async fn bridge(&self, command: Command) -> ToolResult {
        let port = self.editor_port;
        tokio::task::spawn_blocking(move || editor::call(port, command))
            .await
            .unwrap_or_else(|e| {
                Err(crate::tools::ToolError(format!(
                    "the bridge call stopped: {e}"
                )))
            })
    }
}

#[tool_router(router = editor_router, vis = "pub(super)")]
impl FanalorMcp {
    #[tool(
        description = "Ask the running editor (started with `--bridge`: `fanalor-editor`, or `<game>-editor` in a game's own repository) what it has open: the scene path, play state, selection, entity count, and what undo and redo would do."
    )]
    async fn editor_status(&self) -> Result<CallToolResult, ErrorData> {
        answer(self.bridge(Command::Status).await)
    }

    #[tool(
        description = "Read the running editor's open scene, live: every entity's id, name, parent and components as RON."
    )]
    async fn editor_read(&self) -> Result<CallToolResult, ErrorData> {
        answer(self.bridge(Command::Read).await)
    }

    #[tool(
        description = "Add an entity to the running editor's scene, as one undo entry the person can take back with Ctrl+Z. Only while editing."
    )]
    async fn editor_spawn(
        &self,
        Parameters(args): Parameters<EditorSpawnArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::Spawn {
                name: args.name,
                parent: args.parent,
                components: args.components,
            })
            .await,
        )
    }

    #[tool(
        description = "Place an instance of a prefab or a glTF model in the running editor's scene, linked to its file as the asset browser's drop places one: its root at `at` ([x, y] for a 2D prefab, [x, y, z] metres for a 3D one or a model; where the file put it when left out; in the parent's frame when under one), under `parent`. One undo entry, which selects it. Only while editing."
    )]
    async fn editor_instantiate(
        &self,
        Parameters(args): Parameters<EditorInstantiateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let at = match args.at.as_deref() {
            None => None,
            Some(&[x, y]) => Some(DragPoint::D2([x, y])),
            Some(&[x, y, z]) => Some(DragPoint::D3([x, y, z])),
            Some(other) => {
                return answer(Err(ToolError(format!(
                    "`at` is [x, y] in 2D or [x, y, z] in 3D, not {} numbers",
                    other.len()
                ))))
            }
        };
        answer(
            self.bridge(Command::Instantiate {
                path: args.path,
                at,
                parent: args.parent,
            })
            .await,
        )
    }

    #[tool(
        description = "Delete an entity and everything under it in the running editor, as one undo entry. Only while editing."
    )]
    async fn editor_delete(
        &self,
        Parameters(args): Parameters<EditorEntityArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::Delete {
                entity: args.entity,
            })
            .await,
        )
    }

    #[tool(
        description = "Put an entity under another — or make it a root — in the running editor, as one undo entry."
    )]
    async fn editor_reparent(
        &self,
        Parameters(args): Parameters<EditorReparentArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::Reparent {
                entity: args.entity,
                parent: args.parent,
            })
            .await,
        )
    }

    #[tool(description = "Rename an entity in the running editor, as one undo entry.")]
    async fn editor_rename(
        &self,
        Parameters(args): Parameters<EditorRenameArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::Rename {
                entity: args.entity,
                name: args.name,
            })
            .await,
        )
    }

    #[tool(
        description = "Set one component from RON on an entity in the running editor, as one undo entry. While the editor plays, it sets the running game instead, with no undo entry: stopping play puts the authored value back."
    )]
    async fn editor_component_set(
        &self,
        Parameters(args): Parameters<EditorComponentSetArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::ComponentSet {
                entity: args.entity,
                component: args.component,
                ron: args.ron,
            })
            .await,
        )
    }

    #[tool(
        description = "Remove one component from an entity in the running editor, as one undo entry."
    )]
    async fn editor_component_remove(
        &self,
        Parameters(args): Parameters<EditorComponentArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::ComponentRemove {
                entity: args.entity,
                component: args.component,
            })
            .await,
        )
    }

    #[tool(
        description = "Select entities in the running editor, the last the primary; an empty list clears the selection."
    )]
    async fn editor_select(
        &self,
        Parameters(args): Parameters<EditorSelectArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::Select {
                entities: args.entities,
            })
            .await,
        )
    }

    #[tool(description = "Undo or redo the running editor's last edit — the person's or an AI's.")]
    async fn editor_history(
        &self,
        Parameters(args): Parameters<EditorHistoryArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let command = match args.action {
            HistoryAction::Undo => Command::Undo,
            HistoryAction::Redo => Command::Redo,
        };
        answer(self.bridge(command).await)
    }

    #[tool(
        description = "Save the running editor's scene to its file, or to `path` (an asset path ending in .ron), which becomes its file — overwriting what is there. Only while editing."
    )]
    async fn editor_save(
        &self,
        Parameters(args): Parameters<EditorSaveArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(self.bridge(Command::Save { path: args.path }).await)
    }

    #[tool(
        description = "Open the scene at `path` in the running editor, in place of its open scene; its undo history starts over. Refused over unsaved changes unless discard_changes — which throws them away."
    )]
    async fn editor_open(
        &self,
        Parameters(args): Parameters<EditorOpenArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::Open {
                path: args.path,
                discard_changes: args.discard_changes,
            })
            .await,
        )
    }

    #[tool(
        description = "Replace the running editor's scene with an empty, untitled one. Refused over unsaved changes unless discard_changes — which throws them away."
    )]
    async fn editor_new(
        &self,
        Parameters(args): Parameters<EditorNewArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::New {
                discard_changes: args.discard_changes,
            })
            .await,
        )
    }

    #[tool(
        description = "Drive the running editor's play mode: play, pause, step (some fixed steps while paused) or stop (which puts the authored scene back)."
    )]
    async fn editor_play(
        &self,
        Parameters(args): Parameters<EditorPlayArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let command = match args.action {
            PlayAction::Play => Command::Play,
            PlayAction::Pause => Command::Pause,
            PlayAction::Step => Command::Step {
                frames: args.frames.unwrap_or(1),
            },
            PlayAction::Stop => Command::Stop,
        };
        answer(self.bridge(command).await)
    }

    #[tool(
        description = "Hold an input action down for some frames in the running editor's game, as a player would. Only while playing."
    )]
    async fn editor_input(
        &self,
        Parameters(args): Parameters<EditorInputArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::Input {
                action: args.action,
                frames: args.frames,
            })
            .await,
        )
    }
}
