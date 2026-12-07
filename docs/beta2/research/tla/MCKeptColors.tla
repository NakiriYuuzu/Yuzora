--------------------------- MODULE MCKeptColors ---------------------------
(* The model's values for KeptColors (a .cfg can't write sequences).       *)
EXTENDS KeptColors

CONSTANTS s1, s2, s3

MCSpaces == {s1, s2, s3}
MCPalette == <<"c1", "c2">>
\* The status bar's list (every Space, Herdr's order), a pane header's (its
\* own Space) and another order of all of them.
MCLists == <<<<s1, s2, s3>>, <<s3>>, <<s3, s2, s1>>>>
=============================================================================
