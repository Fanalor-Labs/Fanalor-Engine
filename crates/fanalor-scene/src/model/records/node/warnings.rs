//! What a model's file left to defaults, said once for the whole model.

use super::Build;

impl Build<'_> {
    /// What the file left to defaults, said once for the whole model.
    pub(in crate::model::records) fn warn_once(&self) {
        if self.no_range > 0 {
            log::warn!(
                "{}: {} light(s) have no range; each ends at {} m (set it in the instance)",
                self.model.as_str(),
                self.no_range,
                crate::PointLight3D::DEFAULT_RANGE
            );
        }
        if self.joints_unnamed > 0 {
            log::warn!(
                "{}: {} joint(s) share a name with a sibling or hold a '/', so no path reaches \
                 them; their vertices are held with the mesh (rename them in the file)",
                self.model.as_str(),
                self.joints_unnamed
            );
        }
        if self.skins_unread > 0 {
            log::warn!(
                "{}: the skins of {} primitive(s) could not be read; they are drawn unbent",
                self.model.as_str(),
                self.skins_unread
            );
        }
        if self.cameras_fixed > 0 {
            log::warn!(
                "{}: {} camera(s) had a field of view or planes the view cannot draw; \
                 those values are the defaults",
                self.model.as_str(),
                self.cameras_fixed
            );
        }
    }
}
