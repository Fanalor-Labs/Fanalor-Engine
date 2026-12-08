//! The tools that look at a running editor rather than edit its scene:
//! where its frames go, its 3D view's camera, and its viewport's picture.

use fanalor_bridge::Command;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router, ErrorData};
use serde_json::Value;

use super::{EditorProfileArgs, EditorViewCamera3DArgs};
use crate::server::{answer, FanalorMcp};
use crate::tools::editor;

#[tool_router(router = editor_view_router, vis = "pub(in crate::server)")]
impl FanalorMcp {
    #[tool(
        description = "Where the running editor's frames go: frame time and fps, each scope (update, tick, physics/step/solve, draw, ui, present…) with calls, average, worst and own milliseconds and its share of the frame, GPU milliseconds per render pass (scene, lights, bloom, grade, egui…) where the adapter can time them, and counters such as entities and contacts. Records for as long as it needs when recording is off. Play first to profile the game rather than the editor at rest."
    )]
    async fn editor_profile(
        &self,
        Parameters(args): Parameters<EditorProfileArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let port = self.editor_port;
        let frames = args.frames;
        answer(
            tokio::task::spawn_blocking(move || editor::profile(port, frames))
                .await
                .unwrap_or_else(|e| {
                    Err(crate::tools::ToolError(format!("the profile stopped: {e}")))
                }),
        )
    }

    #[tool(
        description = "Show the running editor's 3D view and place its camera: the eye at `position` looking at `target` (metres), `projection` perspective or orthographic — each kept when left out. Answers the camera; an editor_screenshot after it shows the 3D view, lit by the preview sun and sky when the scene has no light or environment of its own."
    )]
    async fn editor_view_camera_3d(
        &self,
        Parameters(args): Parameters<EditorViewCamera3DArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.bridge(Command::ViewCamera3D {
                position: args.position,
                target: args.target,
                projection: args.projection,
            })
            .await,
        )
    }

    #[tool(
        description = "A screenshot of the running editor's viewport as it was last drawn — the 2D view, the 3D view or the game view, whichever is up — the scene lit and graded, without the editor's overlay."
    )]
    async fn editor_screenshot(&self) -> Result<CallToolResult, ErrorData> {
        Ok(match self.bridge(Command::Screenshot).await {
            Ok(Value::Object(mut shot)) => {
                let png = shot
                    .remove("png_base64")
                    .and_then(|v| v.as_str().map(str::to_owned));
                let mut content = vec![ContentBlock::text(Value::Object(shot).to_string())];
                if let Some(png) = png {
                    content.push(ContentBlock::image(png, "image/png"));
                }
                CallToolResult::success(content)
            }
            Ok(other) => CallToolResult::success(vec![ContentBlock::text(other.to_string())]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e.to_string())]),
        })
    }
}
