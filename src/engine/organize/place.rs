// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Place labels from GPS positions, from the `GeoNames` city table embedded in `reverse_geocoder`,
//! without any network access.

use reverse_geocoder::ReverseGeocoder;

pub struct Places {
    geocoder: ReverseGeocoder,
}

impl Places {
    pub fn new() -> Self {
        Self {
            geocoder: ReverseGeocoder::new(),
        }
    }

    /// `City, CC` of the city nearest to the position.
    pub fn label(&self, lat: f64, lon: f64) -> String {
        let record = self.geocoder.search((lat, lon)).record;
        format!("{}, {}", record.name, record.cc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_is_labeled_with_its_nearest_city() {
        let places = Places::new();
        assert_eq!(places.label(38.7223, -9.1393), "Lisbon, PT");
    }
}
