# Generated from FR-KESSEL-047 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/units/ and kessel-proc's tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04 and 2026-12-05;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Slots outside the GOM are labels and values carry a tag no other format shares

  @criterion-01a242e9-9db5-71e0-bd22-c16e90510219
  # crate: the kessel app
  Scenario: A processor's flow stores the slot labels the processor gives with its tree.
    Given a unit event of kind xml whose slot labels spice does not hold
    When its flow runs
    Then spice_label holds each slot label read_xml gave

  @criterion-01a242e9-9db5-71e0-bd22-c17be6da59cf
  # crate: the kessel app
  Scenario: A slot label spice already holds is not stored again.
    Given a spice holding the label of xml named TextureObject
    When the flow of another .tex unit stores its slot labels
    Then spice_label holds that label once
