# Generated from FR-KESSEL-040 (revision 3). Do not hand-edit.
Feature: Spice holds no time but the build's valid time, and nothing across builds

  @criterion-01a24289-b9ed-72a3-9b7a-dd4736f9522a
  # crate: kessel-spice
  Scenario: Only the build carries a time
    Given the spice ontology
    When its tables are listed with their columns
    Then no table other than spice_build has a time column

  @criterion-01a24289-b9ed-72a3-9b7a-dd5feae8a589
  # crate: kessel-spice
  Scenario: Spice holds no link across builds
    Given the spice ontology
    When its tables are listed with their columns
    Then no table has a column that names a row of another build
