//! Shared resource budgets for optional visual work.
//!
//! This policy is deliberately independent of GTK, the playback engine and
//! persisted settings. Platform clients read the existing performance profile
//! and use these limits; it cannot change audio format, devices or user choices.

use crate::settings::app::FreequencyPerformanceProfile;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextureBudget {
    /// Retained cache entries, not the number of covers visible on screen.
    pub entries: usize,
    /// Retained cache bytes, not a process-wide or GPU memory limit.
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisualResourcePolicy {
    max_visualizer_fps: u32,
    decorative_motion: bool,
    pub texture_cache: TextureBudget,
}

impl VisualResourcePolicy {
    pub const fn for_profile(profile: FreequencyPerformanceProfile) -> Self {
        use FreequencyPerformanceProfile::*;
        match profile {
            Economical => Self {
                max_visualizer_fps: 20,
                decorative_motion: false,
                texture_cache: TextureBudget {
                    entries: 4_096,
                    bytes: 16 * 1024 * 1024,
                },
            },
            Balanced | Complete => Self {
                max_visualizer_fps: match profile {
                    Balanced => 30,
                    _ => 180,
                },
                decorative_motion: true,
                texture_cache: TextureBudget {
                    entries: 8_192,
                    bytes: 32 * 1024 * 1024,
                },
            },
        }
    }

    pub fn visualizer_fps(self, configured: u32) -> u32 {
        configured.clamp(1, self.max_visualizer_fps)
    }

    pub const fn reduces_decorative_motion(self) -> bool {
        !self.decorative_motion
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FreequencyPerformanceProfile as Profile;

    #[test]
    fn freequency_visual_resource_policy_preserves_profile_budgets() {
        let economy = VisualResourcePolicy::for_profile(Profile::Economical);
        let balanced = VisualResourcePolicy::for_profile(Profile::Balanced);
        let complete = VisualResourcePolicy::for_profile(Profile::Complete);
        assert_eq!(economy.texture_cache.entries, 4_096);
        assert_eq!(economy.texture_cache.bytes, 16 * 1024 * 1024);
        assert_eq!(balanced.texture_cache.entries, 8_192);
        assert_eq!(balanced.texture_cache.bytes, 32 * 1024 * 1024);
        assert_eq!(balanced.texture_cache, complete.texture_cache);
        assert!(economy.reduces_decorative_motion());
        assert!(!balanced.reduces_decorative_motion());
        assert!(!complete.reduces_decorative_motion());
        for (policy, cap) in [(economy, 20), (balanced, 30), (complete, 180)] {
            assert_eq!(policy.visualizer_fps(0), 1);
            assert_eq!(policy.visualizer_fps(10), 10);
            assert_eq!(policy.visualizer_fps(u32::MAX), cap);
        }
    }
}
