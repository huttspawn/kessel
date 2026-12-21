# Generated from FR-KESSEL-070 (revision 8). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-19;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423.
Feature: Kessel's decoding is one crate anyone can take alone, and each domain is decoded through it in the load's flows, as the team's proven decoder for it decodes it

  @criterion-01a28d84-d07e-7550-8301-821caa823d3b
  # crate: kessel-decode
  Scenario: A tool reads the Jedi Temple's codex entry with kessel-decode alone
    Given a tool whose only kessel dependency is kessel-decode, and the bytes of the codex entry cdx.locations.tython.jedi_temple cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets)
    When the tool decodes the bytes into the entry's tree
    Then the tree's field 40000013a787ee87 holds three entries: key 0x84ff0fc71a1c42c9 with str.cdx string 869181121626112, key 0x0ef6b5fa7da9437e with str.cdx string 869181121626113, and key 0xfae6810148905fd1 with str.sys.codexcategories string 836144233186282
    And the tool opened no database

  @criterion-01a28d84-d07e-7550-8301-821db302d3ce
  # crate: kessel-decode
  Scenario: A tool reads the Jedi Knight's era with kessel-decode alone
    Given a tool whose only kessel dependency is kessel-decode, and the bytes of the singleton qstErasPrototype cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets)
    When the tool decodes them into the eras domain's named facts
    Then the facts give the era spec qstErasPrototype#400000459584dda3#16458619158024900853 its name string 836109873447202, its order 1 and its visibility condition E00089FA11E082A9
    And they give its 65 positions in order, position 3 listing the mission E000F7755A02B770 and position 17 listing two missions
    And the tool opened no database
