//! Which engines a new project may be made on: those that read what this
//! Hub writes (`fanalor_build`'s `standalone::refuses_engine`), of which
//! the New project form offers the released ones. Opening a project and
//! upgrading one ask nothing of this.

use fanalor_build::new_game::standalone::Engine;

use super::versions::{own_tag, ENGINE_REPOSITORY};
use super::Hub;
use crate::engine::EngineSource;

/// What the New project form offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEngines {
    /// The tags, newest first.
    pub tags: Vec<String>,
    /// Whether the engine has others, which are not offered.
    pub others: bool,
}

/// The engine's own repository at `tag`, as a form's field has it.
pub fn release(tag: &str) -> EngineSource {
    EngineSource::Git {
        url: ENGINE_REPOSITORY.to_owned(),
        tag: tag.trim().to_owned(),
    }
}

impl Hub {
    /// Whether a new project can be made on `engine`: one that reads what
    /// this Hub writes, and — for the release a Hub built before it is on
    /// its way to — one that is out. The reason says what to use instead.
    pub fn check_engine(&self, engine: &EngineSource) -> Result<(), String> {
        self.generator.check_engine(engine)?;
        match engine {
            EngineSource::Git { url, tag }
                if url == ENGINE_REPOSITORY
                    && *tag == own_tag()
                    && !self.versions.lists(url, tag) =>
            {
                Engine::released().map(|_| ())
            }
            _ => Ok(()),
        }
    }

    /// The engine's versions ([`super::Versions::offered`]) a new project
    /// can be made on.
    pub fn new_engines(&self) -> NewEngines {
        let released = self.versions.offered(&own_tag());
        let all = released.len();
        let tags: Vec<String> = released
            .into_iter()
            .filter(|tag| self.check_engine(&release(tag)).is_ok())
            .collect();
        NewEngines {
            others: tags.len() < all,
            tags,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use fanalor_testkit::Scratch;

    use super::*;
    use crate::generator::{Dimension, EngineTemplate, NewProject};
    use crate::git::{parse_ls_remote, Version};
    use crate::hub::Versions;
    use crate::paths::HubPaths;
    use crate::toolchain::Toolchain;

    /// A Hub over the engine's template that has read `tags`.
    fn hub(dir: &Scratch, tags: &[&str]) -> Hub {
        let toolchain = Ok(Toolchain {
            cargo: dir.join("no-cargo"),
            rustup: None,
        });
        let mut hub = Hub::with(
            HubPaths::at(dir.join("hub")),
            toolchain,
            Arc::new(EngineTemplate),
        );
        let read: String = tags.iter().map(|t| format!("a\trefs/tags/{t}\n")).collect();
        hub.versions = Versions::Ready {
            url: ENGINE_REPOSITORY.to_owned(),
            versions: parse_ls_remote(&read),
        };
        hub
    }

    /// This Hub's release, and the patch and the minor after it.
    fn own_and_next() -> (String, String, String) {
        let own = Version::parse(&own_tag()).expect("a release");
        let patch = Version {
            patch: own.patch + 1,
            pre: None,
            ..own.clone()
        };
        let minor = Version {
            minor: own.minor + 1,
            patch: 0,
            pre: None,
            ..own.clone()
        };
        (own.tag(), patch.tag(), minor.tag())
    }

    #[test]
    fn of_4_releases_the_2_that_read_a_new_project_are_offered() {
        let dir = Scratch::new("hub-new-engines");
        let (own, patch, minor) = own_and_next();
        let offered = hub(&dir, &["v0.6.6", &own, &patch, &minor]).new_engines();
        assert_eq!(offered.tags, [patch.clone(), own.clone()]);
        assert!(offered.others, "v0.6.6 and {minor} are left out");

        let offered = hub(&dir, &[&own]).new_engines();
        assert_eq!(offered.tags, [own]);
        assert!(!offered.others);
    }

    #[test]
    fn the_hubs_own_release_is_offered_once_it_is_out() {
        let dir = Scratch::new("hub-new-engines-own");
        let (own, ..) = own_and_next();
        // Built on the way to it, and it is not among the tags read.
        let unlisted = hub(&dir, &["v0.6.6"]).check_engine(&release(&own));
        assert_eq!(unlisted, Engine::released().map(|_| ()));
        assert_eq!(hub(&dir, &[&own]).check_engine(&release(&own)), Ok(()));
        // Another repository's tags are not this one's.
        let fork = EngineSource::Git {
            url: "https://example.com/fork".to_owned(),
            tag: own,
        };
        assert_eq!(hub(&dir, &[]).check_engine(&fork), Ok(()));
    }

    #[test]
    fn create_refuses_an_older_engine_writing_0_files_and_queueing_0_tasks() {
        let dir = Scratch::new("hub-new-engines-create");
        let mut hub = hub(&dir, &["v0.6.6"]);
        let request = NewProject {
            name: "my-game".to_owned(),
            title: None,
            dimension: Dimension::D3,
            parent: PathBuf::from(dir.path()),
            engine: release("v0.6.6"),
        };
        let why = hub.create(request.clone()).expect_err("refused");
        assert!(why.contains("v0.6.6's own tools"), "{why}");
        assert!(!request.folder().exists());
        assert!(hub.task(&request.folder()).is_none());
    }
}
