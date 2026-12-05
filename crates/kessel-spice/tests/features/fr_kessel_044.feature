# Generated from FR-KESSEL-044 (revision 5). Do not hand-edit.
Feature: The ontology gains the rev 7 kinds, node tags, columns, register and label kinds in an additive migration

  @criterion-01a242e5-348a-7eb1-969d-23125b67a6e9
  # crate: kessel-spice
  Scenario: spice_unit records a unit of each rev 7 kind: area, room, xml, facefx, scpt, sdef, dds, bnk, wem, acb, gr2, jba, mph, amx, clo.
    Given a spice database migrated to rev 7
    When a unit of each rev 7 kind is recorded
    Then spice_unit holds one unit of each kind area, room, xml, facefx, scpt, sdef, dds, bnk, wem, acb, gr2, jba, mph, amx, clo

  @criterion-01a242e5-348a-7eb1-969d-23262c6b917d
  # crate: kessel-spice
  Scenario: A spice_node carries the tag element, record or chunk, with a class id that is the label id of its name.
    Given a spice database migrated to rev 7
    When a node with tag element, record or chunk is recorded with the label id of its name as its class id
    Then spice_node holds that node with its tag and that class id

  @criterion-01a242e5-348a-7eb1-969d-2338db3ffa32
  # crate: kessel-spice
  Scenario: A spice_fact in an element, record or chunk carries its field as a label id.
    Given a spice database migrated to rev 7 and a node with tag record
    When a fact of that node is recorded with a label id as its field
    Then spice_fact holds that fact with that field

  @criterion-01a242e5-348a-7eb1-969d-234581063663
  # crate: kessel-spice
  Scenario: spice_value holds w beside x, y and z.
    Given a spice database migrated to rev 7
    When a value with x, y, z and w is recorded
    Then spice_value holds its x, y, z and w

  @criterion-01a242e5-348a-7eb1-969d-235dc3a96db0
  # crate: kessel-spice
  Scenario: spice_decode records a decode run's bytes unread.
    Given a spice database migrated to rev 7
    When a decode run is recorded with a number of bytes unread
    Then spice_decode holds that run's bytes unread

  @criterion-01a242e5-348a-7eb1-969d-236503cfee53
  # crate: kessel-spice
  Scenario: spice_script_listed holds, keyed by sdef content, id and flag, the hash.
    Given a spice database migrated to rev 7
    When a scriptdef.list record is recorded with its sdef content, id, flag and hash
    Then spice_script_listed holds that hash under that sdef content, id and flag

  @criterion-01a242e5-348a-7eb1-969d-237d0ddc78b8
  # crate: kessel-spice
  Scenario: spice_label records a label whose of is tag, wwise, or a rev 7 kind.
    Given a spice database migrated to rev 7
    When labels of tag, of wwise and of each rev 7 kind are recorded
    Then spice_label holds each of them

  @criterion-01a242e5-348a-7eb1-969d-23882f384408
  # crate: kessel-spice
  Scenario: The rev 7 migration leaves every table, column and row a spice database held before it as it was.
    Given a spice database at the rev 6 ontology holding a loaded build
    When the rev 7 migration runs
    Then every table, column and row it held before is unchanged
