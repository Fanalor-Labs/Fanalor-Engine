//! The tools that build, test and package, and the ones that place a
//! prefab and make a variant of one.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router, ErrorData};
use serde::Deserialize;

use super::{answer, FanalorMcp};
use crate::tools::project::{run_cargo, CargoJob};
use crate::tools::{prefab, ToolResult};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BuildArgs {
    /// One package ("fanalor-core", a game's crate); absent builds the
    /// workspace.
    #[serde(default)]
    pub package: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TestArgs {
    /// One package; absent tests the workspace.
    #[serde(default)]
    pub package: Option<String>,
    /// Only tests whose names contain this.
    #[serde(default)]
    pub filter: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DistArgs {
    /// A build manifest in the project, relative to its root; absent is
    /// `build.ron`.
    #[serde(default)]
    pub manifest: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct VariantArgs {
    /// The prefab the variant follows, as an asset path.
    pub base: String,
    /// The new variant's asset path, e.g. "prefabs/coin Variant.prefab.ron".
    pub path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct InstantiateArgs {
    /// The scene to place it in, as an asset path.
    pub scene: String,
    /// The prefab — any scene file — as an asset path.
    pub prefab: String,
    /// Where its root goes, in world units.
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    /// Given for a 3D prefab or a glTF model, whose root goes at
    /// (x, y, z) metres; left out for a 2D one.
    #[serde(default)]
    pub z: Option<f32>,
    /// An entity to put it under: an id or a path of names.
    #[serde(default)]
    pub parent: Option<String>,
}

impl FanalorMcp {
    /// `job`, run off the async runtime.
    async fn cargo(&self, job: CargoJob) -> ToolResult {
        let project = self.project.clone();
        tokio::task::spawn_blocking(move || run_cargo(&project, &job))
            .await
            .unwrap_or_else(|e| Err(crate::tools::ToolError(format!("cargo stopped: {e}"))))
    }
}

#[tool_router(router = project_router, vis = "pub(super)")]
impl FanalorMcp {
    #[tool(
        description = "Build one package with cargo, or with none named the workspace — in a game's own repository the game and its editor, which the editor's stamp needs built together. Answers success, time taken and the end of the output."
    )]
    async fn project_build(
        &self,
        Parameters(args): Parameters<BuildArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.cargo(CargoJob::Build {
                package: args.package,
            })
            .await,
        )
    }

    #[tool(
        description = "Run the tests of the workspace, or one package, optionally only those whose names contain a filter. Answers success, time taken and the end of the output."
    )]
    async fn project_test(
        &self,
        Parameters(args): Parameters<TestArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.cargo(CargoJob::Test {
                package: args.package,
                filter: args.filter,
            })
            .await,
        )
    }

    #[tool(
        description = "Package the game with `cargo xtask dist`, from build.ron or another manifest. Writes into dist/; destructive there."
    )]
    async fn project_dist(
        &self,
        Parameters(args): Parameters<DistArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(
            self.cargo(CargoJob::Dist {
                manifest: args.manifest,
            })
            .await,
        )
    }

    #[tool(
        description = "Place an instance of a prefab or a glTF model in a scene, linked to its file as the editor's drop does, its root at x, y — and z for a 3D prefab or a model, which is refused without one — and optionally under a parent. Saves the scene."
    )]
    fn prefab_instantiate(
        &self,
        Parameters(args): Parameters<InstantiateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(prefab::prefab_instantiate(
            &self.project,
            &args.scene,
            &args.prefab,
            prefab::At::new(args.x, args.y, args.z),
            args.parent.as_deref(),
        ))
    }

    #[tool(
        description = "Make a variant of a prefab or a glTF model: a new prefab file whose root is an instance of the base, following every later edit to it — or re-export of the model — but for what the variant overrides (edit those in the editor's prefab mode: a model's variant is where colliders and other components are added). Never overwrites a file."
    )]
    fn prefab_variant(
        &self,
        Parameters(args): Parameters<VariantArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        answer(prefab::prefab_variant(
            &self.project,
            &args.base,
            &args.path,
        ))
    }
}
