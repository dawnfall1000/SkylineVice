"""Source wiring regression: record-time consumers cannot construct pipelines."""
from pathlib import Path
import unittest

ARENA = Path(__file__).resolve().parents[4] / "crates/skylinevice-arena-host/src"


def source(path):
    return (ARENA / path).read_text(encoding="utf-8")


class Prebuild(unittest.TestCase):
    def test_terrain_mount_publishes_prebuilt_bank(self):
        mount = source("abi/startup_full_effect_mount.rs")
        publish = mount.index("archive.composition.full_effects = Some")
        self.assertIn("terrain_compute::prebuild(&owner)", mount[:publish])
        terrain = source("sched/startup_row181_terrain_compute.rs")
        record = terrain.split("impl Dispatch", 1)[1]
        self.assertNotIn("create_compute_pipelines", record)
        self.assertNotIn("full_effects()", record)
        self.assertIn("terrain_compute::retire_device()", source("abi/startup_arena_composition.rs"))

    def test_composition_prebuild_precedes_early_im_publication(self):
        producer = source("startup_output.rs").split("fn skylinevice_publish_early_im", 1)[1]
        self.assertIn("prebuild_composition", producer.split("tail.early_im_published = true", 1)[0])
        consumer = source("abi/startup_arena_regular_composition.rs")
        self.assertIn("renderer.composition_pipeline()?", consumer)
        self.assertNotIn("&tail.prepared.early_im", consumer)


if __name__ == "__main__":
    unittest.main()
