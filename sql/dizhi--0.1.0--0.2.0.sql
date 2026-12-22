-- dizhi 0.1.0 -> 0.2.0
-- Adds dizhi_irr, dizhi_xirr and dizhi_mirr. Existing 16 functions are unchanged.

/* <begin connected objects> */
-- src/lib.rs:251
-- dizhi::dizhi_irr
CREATE  FUNCTION "dizhi_irr"(
	"cashflows" NUMERIC[], /* Array < AnyNumeric > */
	"guess" NUMERIC DEFAULT 0.1 /* AnyNumeric */
) RETURNS NUMERIC /* AnyNumeric */
IMMUTABLE STRICT PARALLEL SAFE
LANGUAGE c /* Rust */
AS 'MODULE_PATHNAME', 'dizhi_irr_wrapper';
/* </end connected objects> */

/* <begin connected objects> */
-- src/lib.rs:286
-- dizhi::dizhi_mirr
CREATE  FUNCTION "dizhi_mirr"(
	"cashflows" NUMERIC[], /* Array < AnyNumeric > */
	"finance_rate" NUMERIC, /* AnyNumeric */
	"reinvest_rate" NUMERIC /* AnyNumeric */
) RETURNS NUMERIC /* AnyNumeric */
IMMUTABLE STRICT PARALLEL SAFE
LANGUAGE c /* Rust */
AS 'MODULE_PATHNAME', 'dizhi_mirr_wrapper';
/* </end connected objects> */

/* <begin connected objects> */
-- src/lib.rs:262
-- dizhi::dizhi_xirr
CREATE  FUNCTION "dizhi_xirr"(
	"cashflows" NUMERIC[], /* Array < AnyNumeric > */
	"dates" date[], /* Array < pgrx :: datum :: Date > */
	"guess" NUMERIC DEFAULT 0.1 /* AnyNumeric */
) RETURNS NUMERIC /* AnyNumeric */
IMMUTABLE STRICT PARALLEL SAFE
LANGUAGE c /* Rust */
AS 'MODULE_PATHNAME', 'dizhi_xirr_wrapper';
/* </end connected objects> */
