//! Textures with layers made off the frame, one at a time and of each a few
//! layers at a time: its files held whole only until they are uploaded.

use std::collections::VecDeque;

use fanalor_jobs::{JobPool, Task};
use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{Device, Queue};

use super::super::levels::{AT_ONCE, STILL_FOR};
use super::super::Textures;
use super::make::{Building, Files, Layer, Plan};
use super::{TextureLayers, KEPT_FOR};

/// One asked for.
#[derive(Debug)]
pub(super) struct Making {
    of: TextureLayers,
    /// For a cutoff another texture stands in for, how many updates running
    /// it has been asked for; `None` for what is made as soon as it can be.
    still: Option<u32>,
    /// Whether it was asked for since the last update.
    asked: bool,
    /// The frame a scene that loads last went on with it, within what it may
    /// spend of a frame: an update leaves it alone.
    ahead: Option<u64>,
    under_way: Option<UnderWay>,
}

/// One being made.
#[derive(Debug)]
struct UnderWay {
    files: Files,
    step: Step,
}

#[derive(Debug)]
enum Step {
    Planning(Task<Plan>),
    Filling {
        plan: Plan,
        building: Box<Building>,
        /// The layers being read, in order: the last is `next - 1`.
        reading: VecDeque<Task<Layer>>,
        next: usize,
    },
}

impl Making {
    pub(super) fn of(&self) -> &TextureLayers {
        &self.of
    }

    /// What was read of its files is of what they were.
    pub(super) fn restart(&mut self) {
        self.under_way = None;
    }

    /// Gives one a load left behind, some seconds ago, to the updates.
    pub(super) fn take_over(&mut self, frame: u64) {
        if self.ahead.is_some_and(|last| last + KEPT_FOR < frame) {
            self.ahead = None;
        }
    }

    /// Whether it waits for its cutoff to stop.
    fn is_held(&self) -> bool {
        self.still.is_some_and(|still| still < STILL_FOR)
    }
}

impl UnderWay {
    /// Starts, on `jobs`, what may be started; answers whether anything came
    /// in — at most one layer uploaded — and whether that was the last.
    fn advance(
        &mut self,
        device: &Device,
        queue: &Queue,
        jobs: &JobPool,
        of: &TextureLayers,
    ) -> Progress {
        if let Step::Planning(task) = &mut self.step {
            let Some(plan) = task.poll() else {
                return Progress::Waiting;
            };
            self.step = Step::Filling {
                plan,
                building: Box::new(Building::new(device, of, plan.size)),
                reading: VecDeque::new(),
                next: 0,
            };
        }
        let Step::Filling {
            plan,
            building,
            reading,
            next,
        } = &mut self.step
        else {
            return Progress::Waiting;
        };
        let layers = self.files.images.len();
        // Where there is no worker the work runs where it is polled.
        let at_once = if jobs.threads() > 1 { AT_ONCE } else { 1 };
        while *next < layers && reading.len() < at_once {
            let (files, at) = (self.files.clone(), *next);
            let (size, read_as) = (plan.size, of.read_as);
            reading.push_back(jobs.submit(move || files.layer(at, size, read_as)));
            *next += 1;
        }
        if let Some(front) = reading.front_mut() {
            let Some(layer) = front.poll() else {
                return Progress::Waiting;
            };
            building.write(queue, *next - reading.len(), layer);
            reading.pop_front();
        }
        if *next == layers && reading.is_empty() {
            Progress::Done
        } else {
            Progress::Came
        }
    }
}

/// What a call did for a texture being made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Waiting,
    Came,
    Done,
}

impl Textures {
    /// Starts making `of` off the frame where there is nothing for it, for
    /// something about to be drawn: [`continue_ahead`](Self::continue_ahead)
    /// makes it, a layer a call, and says when it is there. Nothing for one
    /// there is a texture for.
    pub fn load_ahead(&mut self, of: TextureLayers) {
        if self.layers.made_for(&of.images, of.read_as).is_some() {
            return;
        }
        let now = Some(self.layers.frame);
        let waiting = self.layers.making.iter_mut().find(|m| m.of == of);
        match waiting {
            // A cutoff held back is wanted as it is.
            Some(making) => {
                making.still = None;
                making.ahead = now;
            }
            None => self.layers.making.push(Making {
                of,
                still: None,
                asked: true,
                ahead: now,
                under_way: None,
            }),
        }
    }

    /// Goes on making `of`: `None` once it is there, or is no longer being
    /// made; otherwise whether a layer of it came in, a worker still at the
    /// next where none did.
    pub fn continue_ahead(
        &mut self,
        device: &Device,
        queue: &Queue,
        of: &TextureLayers,
        jobs: &JobPool,
    ) -> Option<bool> {
        let at = self.layers.making.iter().position(|m| m.of == *of)?;
        self.layers.making[at].ahead = Some(self.layers.frame);
        Some(self.advance_layers(device, queue, at, jobs) != Progress::Waiting)
    }

    /// Asks for `of` where another texture stands in for it.
    pub(super) fn ask_layers(&mut self, of: TextureLayers) {
        if let Some(making) = self.layers.making.iter_mut().find(|m| m.of == of) {
            making.asked = true;
            return;
        }
        // One made again for a file that changed is not held back.
        let cutoff = matches!(of.read_as, TextureUse::CutOut { .. });
        let held = cutoff && self.layers.made_for(&of.images, of.read_as).is_none();
        self.layers.making.push(Making {
            still: held.then_some(0),
            of,
            asked: true,
            ahead: None,
            under_way: None,
        });
    }

    /// Goes on with the first that may be made: once an update. What a scene
    /// that loads is making is its own to go on with.
    pub(in crate::textures) fn update_layers(
        &mut self,
        device: &Device,
        queue: &Queue,
        jobs: &JobPool,
    ) {
        self.layers.making.retain_mut(|making| {
            let asked = std::mem::take(&mut making.asked);
            match &mut making.still {
                Some(still) if making.under_way.is_none() => {
                    *still += 1;
                    asked
                }
                _ => true,
            }
        });
        let layers = &self.layers;
        let ready = layers.making.iter().position(|making| {
            let may = making.under_way.is_some()
                || !making.is_held()
                    && (making.still.is_none() || layers.has_room(&making.of.images));
            may && making.ahead.is_none()
        });
        if let Some(at) = ready {
            self.advance_layers(device, queue, at, jobs);
        }
    }

    /// Whether an update has a texture with layers to go on with.
    pub(in crate::textures) fn awaits_layers(&self) -> bool {
        self.layers.making.iter().any(|m| m.ahead.is_none())
    }

    fn advance_layers(
        &mut self,
        device: &Device,
        queue: &Queue,
        at: usize,
        jobs: &JobPool,
    ) -> Progress {
        let largest = device.limits().max_texture_dimension_2d;
        let files = self.files_of(&self.layers.making[at].of.images);
        let making = &mut self.layers.making[at];
        let under_way = making.under_way.get_or_insert_with(|| {
            let to_plan = files.clone();
            UnderWay {
                files,
                step: Step::Planning(jobs.submit(move || Plan::read(&to_plan, largest))),
            }
        });
        let progress = under_way.advance(device, queue, jobs, &making.of);
        if progress == Progress::Done {
            let Making { of, under_way, .. } = self.layers.making.remove(at);
            if let Some(Step::Filling { building, .. }) = under_way.map(|under_way| under_way.step)
            {
                self.finish_building(of, *building);
            }
        }
        progress
    }
}
