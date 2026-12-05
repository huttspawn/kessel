# Generated from FR-KESSEL-054 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_area decodes an area file to its room names and asset table

  @criterion-01a242e5-4461-7f12-8e12-e145b9a5190b
  # crate: kessel-proc (its area module)
  Scenario: An area's tree is a record holding each room name its area.dat lists.
    Given Hutta's area.dat (/resources/world/areas/4611686019802841877/area.dat) from the live install
    When read_area decodes it
    Then its tree is a record holding each room name the file lists at 0x56, in file order

  @criterion-01a242e5-4461-7f12-8e12-e15432225a15
  # crate: kessel-proc (its area module)
  Scenario: Each asset of an area is a record of its u64 asset id and its path.
    Given Hutta's area.dat from the live install
    When read_area decodes it
    Then each asset in its asset table is a record of its asset id and its path

  @criterion-01a242e5-4461-7f12-8e12-e16d3d61976f
  # crate: kessel-proc (its area module)
  Scenario: read_area reads the asset table to exactly the second section offset.
    Given Hutta's area.dat from the live install
    When read_area decodes it
    Then the last asset ends at the offset the u32 at 0x24 gives
