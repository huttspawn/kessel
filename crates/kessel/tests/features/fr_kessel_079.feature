# Generated from FR-KESSEL-079 (revision 9). Do not hand-edit.
# Fixtures: none; each scenario's builds are made by the test.
Feature: Every reference one object makes to another is a link, named by the field that holds it

  @criterion-01a2a4cd-2d76-75b3-9584-0e2f5235982d
  # crate: the kessel app
  Scenario: What an object names, and stops naming
    Given two builds of one line made for the test: in the first an object names a second by its GUID in one field and a third by its FQN in a list another field holds; in the second build it no longer names the third
    When kessel loads the first, then the second
    Then as of the first build the object links to the second and to the third, each by the field that holds it
    And as of the second build a walk from the object reaches the second object and not the third
