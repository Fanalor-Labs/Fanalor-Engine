//! A ragdoll in the frame (stage 177a), on the courtyard character with a
//! test-made ragdoll of 11 bones, headless: switched on it falls, settles
//! within its limits and drives every joint where its part is drawn,
//! moving as the clip moved it; switched off, owner gone or saved, it
//! leaves nothing; while on, its owner says no footsteps and IK leaves it
//! alone; a predicted player walks through it uncorrected; and it falls
//! the same twice.

mod falling;
mod held;
mod leaving;
mod predicted;
mod rig;
