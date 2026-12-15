//! What a model's file left to defaults, said once for the whole model.

use super::Build;

impl Build<'_> {
    /// What the file left to defaults or could not have as it asked, each
    /// a line to say once for the whole model.
    pub(in crate::model::records) fn warnings(&self) -> Vec<String> {
        let model = self.model.as_str();
        let mut said = Vec::new();
        if self.no_range > 0 {
            said.push(format!(
                "{model}: {} light(s) have no range; each ends at {} m (set it in the instance)",
                self.no_range,
                crate::PointLight3D::DEFAULT_RANGE
            ));
        }
        if self.joints_unnamed > 0 {
            said.push(format!(
                "{model}: {} joint(s) share a name with a sibling or hold a '/', so no path reaches \
                 them; their vertices are held with the mesh (rename them in the file)",
                self.joints_unnamed
            ));
        }
        if self.skins_unread > 0 {
            said.push(format!(
                "{model}: the skins of {} primitive(s) could not be read; they are drawn unbent",
                self.skins_unread
            ));
        }
        if self.cameras_fixed > 0 {
            said.push(format!(
                "{model}: {} camera(s) had a field of view or planes the view cannot draw; \
                 those values are the defaults",
                self.cameras_fixed
            ));
        }
        if self.named_without_mesh > 0 {
            said.push(format!(
                "{model}: {} node(s) named for collision have no mesh; they collide with nothing",
                self.named_without_mesh
            ));
        }
        if self.capsules_lying > 0 {
            said.push(format!(
                "{model}: {} UCP_ node(s) are wider in x or z than tall in y, as their scale \
                 leaves them, and a capsule stands along y; each collides as its hull instead",
                self.capsules_lying
            ));
        }
        if self.unbounded > 0 {
            said.push(format!(
                "{model}: {} UBX_, USP_ or UCP_ node(s) have a mesh whose bounds the file does not \
                 declare; each collides as its hull instead",
                self.unbounded
            ));
        }
        if self.thickened > 0 {
            said.push(format!(
                "{model}: {} UBX_ node(s) have a flat mesh; each box is given {} m of thickness \
                 there",
                self.thickened,
                2.0 * super::named::LEAST_HALF_THICKNESS
            ));
        }
        if self.names.unpaired > 0 {
            said.push(format!(
                "{model}: {} UCX_, UBX_, USP_ or UCP_ node(s) name no render mesh of the model \
                 (UCX_<Mesh> or UCX_<Mesh>_NN); each still collides and is not drawn",
                self.names.unpaired
            ));
        }
        said
    }
}
