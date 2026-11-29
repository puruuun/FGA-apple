use std::time::Duration;

use crate::automata_error::{AutomataError, AutomataResult};
use crate::location::Location;
use crate::r#match::Match;
use crate::pattern::Pattern;
use crate::region::Region;

pub trait AutomataApi {
    type Pattern: Pattern;

    fn get_pattern(&self, region: Region, tag: &str) -> AutomataResult<Self::Pattern>;

    fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E>;

    fn use_color<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E>;

    fn wait(&self, duration: Duration, apply_multiplier: bool) -> AutomataResult<()>;

    fn click(&self, location: Location, times: i32) -> AutomataResult<()>;

    fn click_region(&self, region: Region, times: i32) -> AutomataResult<()> {
        self.click(region.center(), times)
    }

    fn contains(&self, region: Region, image: &Self::Pattern) -> AutomataResult<bool> {
        self.exists(region, image, Duration::ZERO, None)
    }

    fn contains_collection(
        &self,
        region: Region,
        images: &[&Self::Pattern],
    ) -> AutomataResult<bool> {
        for image in images {
            if self.contains(region, image)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn find(
        &self,
        region: Region,
        pattern: &Self::Pattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Option<Match>> {
        Ok(self
            .find_all(region, pattern, similarity)?
            .into_iter()
            .next())
    }

    fn find_collection(
        &self,
        region: Region,
        patterns: &[&Self::Pattern],
        similarity: Option<f64>,
    ) -> AutomataResult<Option<Match>> {
        for pattern in patterns {
            if let Some(found) = self.find(region, pattern, similarity)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    fn exists(
        &self,
        region: Region,
        image: &Self::Pattern,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool>;

    fn wait_vanish(
        &self,
        region: Region,
        image: &Self::Pattern,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool>;

    fn find_all(
        &self,
        region: Region,
        pattern: &Self::Pattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>>;

    fn is_white(&self, region: Region) -> AutomataResult<bool>;

    fn is_black(&self, region: Region) -> AutomataResult<bool>;

    fn detect_text(&self, region: Region, outlined_text: bool) -> AutomataResult<String>;

    fn exists_map(
        &self,
        items: &[(&Self::Pattern, Region)],
        timeout: Duration,
        similarity: Option<f64>,
        require_all: bool,
    ) -> AutomataResult<bool>;
}

pub trait LocationExt {
    fn click<A: AutomataApi>(self, api: &A, times: i32) -> AutomataResult<()>;
}

impl LocationExt for Location {
    fn click<A: AutomataApi>(self, api: &A, times: i32) -> AutomataResult<()> {
        api.click(self, times)
    }
}

pub trait DurationExt {
    fn wait<A: AutomataApi>(self, api: &A, apply_multiplier: bool) -> AutomataResult<()>;
}

impl DurationExt for Duration {
    fn wait<A: AutomataApi>(self, api: &A, apply_multiplier: bool) -> AutomataResult<()> {
        api.wait(self, apply_multiplier)
    }
}

pub trait RegionExt {
    fn get_pattern<A: AutomataApi>(self, api: &A, tag: &str) -> AutomataResult<A::Pattern>;

    fn click<A: AutomataApi>(self, api: &A, times: i32) -> AutomataResult<()>;

    fn contains<A: AutomataApi>(self, api: &A, image: &A::Pattern) -> AutomataResult<bool>;

    fn contains_collection<A: AutomataApi>(
        self,
        api: &A,
        images: &[&A::Pattern],
    ) -> AutomataResult<bool>;

    fn find<A: AutomataApi>(
        self,
        api: &A,
        pattern: &A::Pattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Option<Match>>;

    fn find_collection<A: AutomataApi>(
        self,
        api: &A,
        patterns: &[&A::Pattern],
        similarity: Option<f64>,
    ) -> AutomataResult<Option<Match>>;

    fn exists<A: AutomataApi>(
        self,
        api: &A,
        image: &A::Pattern,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool>;

    fn wait_vanish<A: AutomataApi>(
        self,
        api: &A,
        image: &A::Pattern,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool>;

    fn find_all<A: AutomataApi>(
        self,
        api: &A,
        pattern: &A::Pattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>>;

    fn is_white<A: AutomataApi>(&self, api: &A) -> AutomataResult<bool>;

    fn is_black<A: AutomataApi>(&self, api: &A) -> AutomataResult<bool>;

    fn detect_text<A: AutomataApi>(self, api: &A, outlined_text: bool) -> AutomataResult<String>;
}

impl RegionExt for Region {
    fn get_pattern<A: AutomataApi>(self, api: &A, tag: &str) -> AutomataResult<A::Pattern> {
        api.get_pattern(self, tag)
    }

    fn click<A: AutomataApi>(self, api: &A, times: i32) -> AutomataResult<()> {
        api.click_region(self, times)
    }

    fn contains<A: AutomataApi>(self, api: &A, image: &A::Pattern) -> AutomataResult<bool> {
        api.contains(self, image)
    }

    fn contains_collection<A: AutomataApi>(
        self,
        api: &A,
        images: &[&A::Pattern],
    ) -> AutomataResult<bool> {
        api.contains_collection(self, images)
    }

    fn find<A: AutomataApi>(
        self,
        api: &A,
        pattern: &A::Pattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Option<Match>> {
        api.find(self, pattern, similarity)
    }

    fn find_collection<A: AutomataApi>(
        self,
        api: &A,
        patterns: &[&A::Pattern],
        similarity: Option<f64>,
    ) -> AutomataResult<Option<Match>> {
        api.find_collection(self, patterns, similarity)
    }

    fn exists<A: AutomataApi>(
        self,
        api: &A,
        image: &A::Pattern,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        api.exists(self, image, timeout, similarity)
    }

    fn wait_vanish<A: AutomataApi>(
        self,
        api: &A,
        image: &A::Pattern,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        api.wait_vanish(self, image, timeout, similarity)
    }

    fn find_all<A: AutomataApi>(
        self,
        api: &A,
        pattern: &A::Pattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        api.find_all(self, pattern, similarity)
    }

    fn is_white<A: AutomataApi>(&self, api: &A) -> AutomataResult<bool> {
        api.is_white(*self)
    }

    fn is_black<A: AutomataApi>(&self, api: &A) -> AutomataResult<bool> {
        api.is_black(*self)
    }

    fn detect_text<A: AutomataApi>(self, api: &A, outlined_text: bool) -> AutomataResult<String> {
        api.detect_text(self, outlined_text)
    }
}

pub trait PatternMapExt<P> {
    fn exists<A: AutomataApi<Pattern = P>>(
        &self,
        api: &A,
        timeout: Duration,
        similarity: Option<f64>,
        require_all: bool,
    ) -> AutomataResult<bool>;
}

impl<P> PatternMapExt<P> for [(&P, Region)] {
    fn exists<A: AutomataApi<Pattern = P>>(
        &self,
        api: &A,
        timeout: Duration,
        similarity: Option<f64>,
        require_all: bool,
    ) -> AutomataResult<bool> {
        api.exists_map(self, timeout, similarity, require_all)
    }
}
