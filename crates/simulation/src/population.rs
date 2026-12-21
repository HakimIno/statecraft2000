use crate::Nation;

/// Each eligible worker has at most one assignment. Existing jobs take priority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Employment {
    pub regular: u32,
    pub construction: u32,
    pub available: u32,
}

impl Employment {
    pub fn employed(self) -> u32 {
        self.regular + self.construction
    }
}

impl Nation {
    pub fn employment(&self) -> Employment {
        let regular = self.jobs.min(self.workers);
        let construction = self.project.map_or(0, |p| p.workers);
        Employment {
            regular,
            construction,
            available: self.workers - regular - construction,
        }
    }

    pub fn unmet_households(&self) -> u32 {
        self.households.saturating_sub(self.housing_slots)
    }
}

#[cfg(test)]
mod tests {
    use crate::Simulation;

    #[test]
    fn excess_jobs_and_capacity_do_not_create_people() {
        let snapshot = Simulation::new(42).snapshot();
        let mut nation = snapshot.nation(snapshot.nations()[0]).unwrap().clone();
        nation.jobs = u32::MAX;
        nation.housing_slots = u32::MAX;
        assert_eq!(nation.employment().employed(), nation.workers);
        assert_eq!(nation.employment().available, 0);
        assert_eq!(nation.unmet_households(), 0);
    }
}
