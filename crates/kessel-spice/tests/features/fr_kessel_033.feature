# Generated from FR-KESSEL-033 (revision 5). Do not hand-edit.
Feature: Names and references resolve by join within the same build, never by copy

  @criterion-01a24289-b786-7682-9a6c-bfb0b39e92d5
  # crate: kessel-spice
  Scenario: A string ref resolves to its string
    Given a value whose field's declared type is a string ref
    When it is joined to spice_string within its build
    Then it reaches the entry whose id2 is the value shifted right 32 bits and whose id1 is its low 32 bits

  @criterion-01a24289-b786-7682-9a6c-bfca10338449
  # crate: kessel-spice
  Scenario: A GUID resolves to its object
    Given a GUID value in an object of a build
    When it is joined to spice_object within that build
    Then it reaches the object whose guid is that value

  @criterion-01a24289-b786-7682-9a6c-bfd4f0041e1e
  # crate: kessel-spice
  Scenario: A class ref resolves to its type
    Given a class-ref value in an object of a build
    When it is joined to spice_gom_type within that build
    Then it reaches the type record with that id in the build's client.gom

  @criterion-01a24289-b786-7682-9a6c-bfe13fe546d2
  # crate: kessel-spice
  Scenario: An enum resolves one-based
    Given an enum value whose wire value is n
    When it is joined to spice_gom_member within its build
    Then it reaches the member at index n - 1 of the field's enum

  @criterion-01a24289-b786-7682-9a6c-bffa28761ef5
  # crate: kessel-spice
  Scenario: References resolve only within their build
    Given a GUID value whose object only another build holds
    When it is joined to spice_object within its own build
    Then it does not resolve
