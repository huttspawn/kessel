# Generated from FR-KESSEL-045 (revision 5). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Every unit of a rev 7 format that is not a register decodes to one tree in the same tables as a GOM object's

  @criterion-01a242e5-41fb-71c2-a788-57d74fbe5641
  # crate: kessel-proc (its xml module)
  Scenario: After a unit of a rev 7 kind is decoded, spice_unit.tree names its tree, whose nodes, facts and values are in spice_node, spice_fact and spice_value.
    Given a .tex unit from the live install
    When read_xml decodes it
    Then spice_unit.tree names a tree whose nodes, facts and values are rows of spice_node, spice_fact and spice_value

  @criterion-01a242e5-41fb-71c2-a788-57e32c2ed75d
  # crate: kessel-proc
  Scenario: Two units of a rev 7 kind whose bytes differ but whose canonical decoding is the same name one tree.
    Given two units of one rev 7 kind whose bytes differ and whose canonical decoding is the same
    When both are decoded
    Then their spice_unit.tree names the same tree

  @criterion-01a242e5-41fb-71c2-a788-57fd6281325e
  # crate: kessel-proc
  Scenario: Decoding a unit of a rev 7 kind whose tree spice already holds adds no spice_node, spice_fact or spice_value rows.
    Given a spice that holds the tree of a unit of a rev 7 kind
    When another unit with that canonical decoding is decoded
    Then no spice_node, spice_fact or spice_value row is added

  @criterion-01a242e5-41fb-71c2-a788-5801c2cfcacc
  # crate: kessel-proc
  Scenario: One query over spice_fact and spice_label reaches the facts of a GOM object's tree and of a rev 7 unit's tree alike.
    Given a spice holding a decoded GOM object and a decoded .tex unit
    When the agent queries spice_fact joined to spice_label by slot name
    Then facts of both trees are answered by that one query
