//! Each face's live marks: where a number line's inputs, a phase ring's
//! hands, a body's corner, a contour's voice, a bar's beat, a taps face's
//! running edge, and a transfer face's input stand now. The overlay draws
//! them on every frame, so setting one moves no generation, only the
//! marks' count (module-faces.md, Reduced motion). A face's image and its
//! bands are here too: they are drawn with the controls.

use super::PanelValues;

impl PanelValues {
    /// Sets what a number line shows live. Gives whether it changed, so the
    /// caller asks for a frame only then. No generation moves: the overlay
    /// and the paint list read it on every frame.
    pub fn set_line_live(&mut self, module: u32, widget: usize, live: crate::number_line::LineLive) -> bool {
        if self.line_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.line_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Sets what a phase ring shows live, and its handles' places, which
    /// follow its phases (Phase Shift's arc ends at the input's hand plus
    /// the offset). Gives whether anything changed. No generation moves:
    /// the overlay draws a ring's live marks and its handle on every frame.
    pub fn set_ring_live(
        &mut self,
        module: u32,
        widget: usize,
        live: crate::phase_ring::RingLive,
        handles: Vec<crate::HandlePlace>,
    ) -> bool {
        let mut changed = false;
        if let Some(face) = self.values.get_mut(&(module, widget)).and_then(|v| v.face.as_mut())
            && face.handles != handles
        {
            face.handles = handles;
            changed = true;
        }
        if self.ring_live.get(&(module, widget)) != Some(&live) {
            self.ring_live.insert((module, widget), live);
            changed = true;
        }
        if changed {
            self.marks += 1;
        }
        changed
    }

    /// Sets how far a body face's body swings. Gives whether it changed. No
    /// generation moves: the overlay draws the swing on every frame.
    pub fn set_body_live(&mut self, module: u32, widget: usize, live: crate::BodyLive) -> bool {
        if self.body_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.body_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Sets where a contour face's voice is. Gives whether it changed. No
    /// generation moves: the overlay draws the dot on every frame.
    pub fn set_contour_live(&mut self, module: u32, widget: usize, live: crate::ContourLive) -> bool {
        if self.contour_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.contour_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Sets where a bar face's transport is. Gives whether it changed. No
    /// generation moves: the overlay draws the fill on every frame.
    pub fn set_bar_live(&mut self, module: u32, widget: usize, live: crate::BarLive) -> bool {
        if self.bar_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.bar_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Where a bar face's transport is, if it has read anything.
    pub fn bar_live(&self, module: u32, widget: usize) -> Option<&crate::BarLive> {
        self.bar_live.get(&(module, widget))
    }

    /// Sets how lit a lamp column's cells are. Gives whether it changed.
    /// No generation moves: the overlay draws the fills on every frame.
    pub fn set_lamps_live(&mut self, module: u32, widget: usize, live: crate::LampsLive) -> bool {
        if self.lamps_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.lamps_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// How lit a lamp column's cells are, if it has read anything.
    pub fn lamps_live(&self, module: u32, widget: usize) -> Option<&crate::LampsLive> {
        self.lamps_live.get(&(module, widget))
    }

    /// Sets what a slice face shows. Gives whether it changed. No
    /// generation moves: the overlay draws it on every frame.
    pub fn set_slice_live(&mut self, module: u32, widget: usize, live: crate::SliceLive) -> bool {
        if self.slice_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.slice_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// What a slice face shows, if it has read anything.
    pub fn slice_live(&self, module: u32, widget: usize) -> Option<&crate::SliceLive> {
        self.slice_live.get(&(module, widget))
    }

    /// Sets the tones of a stems face. Gives whether they changed. No
    /// generation moves: the overlay draws them on every frame.
    pub fn set_stems_live(&mut self, module: u32, widget: usize, live: crate::StemsLive) -> bool {
        if self.stems_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.stems_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// The tones of a stems face, if it has read any.
    pub fn stems_live(&self, module: u32, widget: usize) -> Option<&crate::StemsLive> {
        self.stems_live.get(&(module, widget))
    }

    /// Sets where a taps face's running edge is. Gives whether it changed.
    /// No generation moves: the overlay draws the edge on every frame.
    pub fn set_taps_live(&mut self, module: u32, widget: usize, live: crate::TapsLive) -> bool {
        if self.taps_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.taps_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Sets what a face of voice cells shows. Gives whether it changed. No
    /// generation moves: the overlay and the paint list draw it on every
    /// frame.
    pub fn set_voices_live(&mut self, module: u32, widget: usize, live: crate::VoicesLive) -> bool {
        if self.voices_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.voices_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Sets what a face of part cells shows. Gives whether it changed. No
    /// generation moves: the overlay and the paint list draw it on every
    /// frame.
    pub fn set_parts_live(&mut self, module: u32, widget: usize, live: crate::PartsLive) -> bool {
        if self.parts_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.parts_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// What a face of part cells shows, if it has read anything.
    pub fn parts_live(&self, module: u32, widget: usize) -> Option<&crate::PartsLive> {
        self.parts_live.get(&(module, widget))
    }

    /// What a face of voice cells shows, if it has read anything.
    pub fn voices_live(&self, module: u32, widget: usize) -> Option<&crate::VoicesLive> {
        self.voices_live.get(&(module, widget))
    }

    /// Where a taps face's running edge is, if it has read anything.
    pub fn taps_live(&self, module: u32, widget: usize) -> Option<&crate::TapsLive> {
        self.taps_live.get(&(module, widget))
    }

    /// Sets where a transfer face's input lands. Gives whether it changed.
    /// No generation moves: the overlay draws the dot on every frame.
    pub fn set_transfer_live(&mut self, module: u32, widget: usize, live: crate::TransferLive) -> bool {
        if self.transfer_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.transfer_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Where a transfer face's input lands, if it has read anything.
    pub fn transfer_live(&self, module: u32, widget: usize) -> Option<&crate::TransferLive> {
        self.transfer_live.get(&(module, widget))
    }

    /// Where a contour face's voice is, if it has read anything.
    pub fn contour_live(&self, module: u32, widget: usize) -> Option<&crate::ContourLive> {
        self.contour_live.get(&(module, widget))
    }

    /// How far a body face's body swings, if it has read anything.
    pub fn body_live(&self, module: u32, widget: usize) -> Option<&crate::BodyLive> {
        self.body_live.get(&(module, widget))
    }

    /// What a phase ring shows live, if it has read anything.
    pub fn ring_live(&self, module: u32, widget: usize) -> Option<&crate::phase_ring::RingLive> {
        self.ring_live.get(&(module, widget))
    }

    /// What a number line shows live, if it has read anything.
    pub fn line_live(&self, module: u32, widget: usize) -> Option<&crate::number_line::LineLive> {
        self.line_live.get(&(module, widget))
    }

    /// The newest live marks of face `widget` on module `module`, whose
    /// still picture is `picture`, for the frame budget: `None` for a face
    /// that draws no live marks, as a response curve or a chain, and
    /// `Some(None)` before its first reading. A taps face at rest asks for
    /// no frames.
    pub(crate) fn newest_marks(
        &self,
        picture: &crate::face::FacePicture,
        module: u32,
        widget: usize,
    ) -> Option<Option<crate::budget::Newest<'_>>> {
        use crate::budget::Newest;
        use crate::face::FacePicture;
        let key = (module, widget);
        Some(match picture {
            FacePicture::NumberLine(_) => self.line_live.get(&key).map(Newest::Line),
            FacePicture::PhaseRing(_) => self.ring_live.get(&key).map(Newest::Ring),
            FacePicture::Body(_) => self.body_live.get(&key).map(Newest::Body),
            FacePicture::Contour(_) | FacePicture::Wave(_) | FacePicture::Sweep(_) => {
                self.contour_live.get(&key).map(Newest::Contour)
            }
            FacePicture::Bar(_) | FacePicture::Rows(_) => self.bar_live.get(&key).map(Newest::Bar),
            // A fork's two ways light as two lamps do.
            FacePicture::Lamps(_) | FacePicture::Fork(_) => self.lamps_live.get(&key).map(Newest::Lamps),
            FacePicture::Voices(_) => self.voices_live.get(&key).map(Newest::Voices),
            FacePicture::Parts(_) => self.parts_live.get(&key).map(Newest::Parts),
            FacePicture::Taps(_) => self.taps_live.get(&key).filter(|live| live.shows()).map(Newest::Taps),
            FacePicture::Transfer(_) => self.transfer_live.get(&key).map(Newest::Transfer),
            FacePicture::Slice => self.slice_live.get(&key).map(Newest::Slice),
            FacePicture::Stems(_) => self.stems_live.get(&key).map(Newest::Stems),
            FacePicture::Response
            | FacePicture::Phase
            | FacePicture::TimeTrace
            | FacePicture::Chain(_)
            | FacePicture::Split(_)
            | FacePicture::Slopes(_)
            | FacePicture::ChordKeys(_)
            | FacePicture::Notes(_)
            | FacePicture::Fan(_)
            | FacePicture::StateSpace(_)
            | FacePicture::Splits(_) => {
                return None;
            }
        })
    }

    /// Sets a face's image. It is drawn with the controls, so they are built
    /// again, which a new image is rare enough for.
    pub fn set_face_image(&mut self, module: u32, widget: usize, image: std::sync::Arc<crate::FaceImage>) {
        self.face_images.insert((module, widget), image);
        self.generation = super::NEXT_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.live = self.generation;
    }

    /// A face's image, if one is worked out.
    pub fn face_image(&self, module: u32, widget: usize) -> Option<&std::sync::Arc<crate::FaceImage>> {
        self.face_images.get(&(module, widget))
    }

    /// The bands of the face at `key`: one for each handle whose first axis
    /// has one.
    pub(super) fn face_bands(&self, key: (u32, usize), face: &crate::face::FaceView) -> Vec<[f32; 2]> {
        let axes = face.handles.iter().filter_map(|handle| handle.axes.first());
        axes.filter_map(|axis| self.band(key.0, key.1, &axis.param)).collect()
    }
}
