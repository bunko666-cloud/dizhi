-- 帝雉 dizhi 0.1.0 — PostgreSQL 19.0 功能與整合驗證
\set ON_ERROR_STOP off
\pset pager off
BEGIN;
SET LOCAL statement_timeout = '30s';
SET LOCAL temp_file_limit = '256MB';

CREATE TEMP TABLE chk(id serial, item text, ok boolean, got text, expected text);
CREATE FUNCTION pg_temp.ck(item text, got text, expected text) RETURNS void LANGUAGE sql AS
$$ INSERT INTO chk(item, ok, got, expected) VALUES (item, got IS NOT DISTINCT FROM expected, got, expected) $$;
CREATE FUNCTION pg_temp.ck_true(item text, got boolean) RETURNS void LANGUAGE sql AS
$$ INSERT INTO chk(item, ok, got, expected) VALUES (item, got IS TRUE, got::text, 'true') $$;
CREATE FUNCTION pg_temp.ck_err(item text, stmt text, want_state text) RETURNS void LANGUAGE plpgsql AS $$
DECLARE st text;
BEGIN
  BEGIN
    EXECUTE stmt;
    st := 'no error';
  EXCEPTION WHEN OTHERS THEN
    st := SQLSTATE;
  END;
  INSERT INTO chk(item, ok, got, expected) VALUES (item, st = want_state, st, want_state);
END $$;

\echo === T01 catalog ===
SELECT pg_temp.ck('catalog: 16 dizhi functions', count(*)::text, '16') FROM pg_proc WHERE proname LIKE 'dizhi\_%';
SELECT pg_temp.ck('catalog: all IMMUTABLE', count(*)::text, '16') FROM pg_proc WHERE proname LIKE 'dizhi\_%' AND provolatile = 'i';
SELECT pg_temp.ck('catalog: all PARALLEL SAFE', count(*)::text, '16') FROM pg_proc WHERE proname LIKE 'dizhi\_%' AND proparallel = 's';
SELECT pg_temp.ck('catalog: all STRICT', count(*)::text, '16') FROM pg_proc WHERE proname LIKE 'dizhi\_%' AND proisstrict;
SELECT pg_temp.ck('catalog: extension version', extversion, '0.1.0') FROM pg_extension WHERE extname = 'dizhi';

\echo === T02 dizhi_allocate_exact ===
SELECT dizhi_allocate_exact(1000, ARRAY[1, 2, 3], 0) AS sample_allocate_exact;
SELECT pg_temp.ck('alloc_exact 100 [1,1,1] s=0', dizhi_allocate_exact(100, ARRAY[1,1,1])::text, '{34,33,33}');
SELECT pg_temp.ck('alloc_exact -100 [1,1,1] s=0', dizhi_allocate_exact(-100, ARRAY[1,1,1])::text, '{-34,-33,-33}');
SELECT pg_temp.ck('alloc_exact 100 [1,2,3] s=2', dizhi_allocate_exact(100, ARRAY[1,2,3], 2)::text, '{16.67,33.33,50.00}');
SELECT pg_temp.ck('alloc_exact 1000 [1,2,3] s=0', dizhi_allocate_exact(1000, ARRAY[1,2,3], 0)::text, '{167,333,500}');
SELECT pg_temp.ck('alloc_exact 100 [0,1,1] s=0', dizhi_allocate_exact(100, ARRAY[0,1,1], 0)::text, '{0,50,50}');
SELECT pg_temp.ck('alloc_exact 0 [1,2] s=2', dizhi_allocate_exact(0, ARRAY[1,2], 2)::text, '{0.00,0.00}');
SELECT pg_temp.ck('alloc_exact decimal weights', dizhi_allocate_exact(1000, ARRAY[0.15,0.35,0.50], 0)::text, '{150,350,500}');
SELECT pg_temp.ck('alloc_exact scale 6', dizhi_allocate_exact(1, ARRAY[1,1,1], 6)::text, '{0.333334,0.333333,0.333333}');
SELECT pg_temp.ck_true('alloc_exact exact sum over 1..100',
  (SELECT bool_and((SELECT sum(x) FROM unnest(dizhi_allocate_exact(g, ARRAY[3,7,11,13], 2)) x) = round(g::numeric, 2))
   FROM generate_series(1, 100) g));
SELECT pg_temp.ck('alloc_exact NULL total', dizhi_allocate_exact(NULL, ARRAY[1,2])::text, NULL);
SELECT pg_temp.ck('alloc_exact NULL weights', dizhi_allocate_exact(100, NULL)::text, NULL);
SELECT pg_temp.ck_err('alloc_exact empty weights -> 22023', $$SELECT dizhi_allocate_exact(100, ARRAY[]::numeric[])$$, '22023');
SELECT pg_temp.ck_err('alloc_exact zero sum weights -> 22023', $$SELECT dizhi_allocate_exact(100, ARRAY[0,0])$$, '22023');
SELECT pg_temp.ck_err('alloc_exact negative weight -> 22023', $$SELECT dizhi_allocate_exact(100, ARRAY[1,-1])$$, '22023');
SELECT pg_temp.ck_err('alloc_exact NULL element -> 22023', $$SELECT dizhi_allocate_exact(100, ARRAY[1,NULL,2])$$, '22023');
SELECT pg_temp.ck_err('alloc_exact scale -1 -> 22023', $$SELECT dizhi_allocate_exact(100, ARRAY[1,2], -1)$$, '22023');
SELECT pg_temp.ck_err('alloc_exact scale 7 -> 22023', $$SELECT dizhi_allocate_exact(100, ARRAY[1,2], 7)$$, '22023');
SELECT pg_temp.ck_err('alloc_exact NaN total -> 22023', $$SELECT dizhi_allocate_exact('NaN'::numeric, ARRAY[1,2])$$, '22023');

\echo === T03 dizhi_allocate_equal ===
SELECT pg_temp.ck('alloc_equal 100/3 s=0', dizhi_allocate_equal(100, 3)::text, '{34,33,33}');
SELECT pg_temp.ck('alloc_equal -100/3 s=0', dizhi_allocate_equal(-100, 3)::text, '{-34,-33,-33}');
SELECT pg_temp.ck('alloc_equal 100/3 s=2', dizhi_allocate_equal(100, 3, 2)::text, '{33.34,33.33,33.33}');
SELECT pg_temp.ck('alloc_equal 10/4 s=0', dizhi_allocate_equal(10, 4, 0)::text, '{3,3,2,2}');
SELECT pg_temp.ck('alloc_equal 0/3 s=2', dizhi_allocate_equal(0, 3, 2)::text, '{0.00,0.00,0.00}');
SELECT pg_temp.ck('alloc_equal 100/1 s=0', dizhi_allocate_equal(100, 1)::text, '{100}');
SELECT pg_temp.ck('alloc_equal NULL', dizhi_allocate_equal(NULL, 3)::text, NULL);
SELECT pg_temp.ck_err('alloc_equal parts 0 -> 22023', $$SELECT dizhi_allocate_equal(100, 0)$$, '22023');
SELECT pg_temp.ck_err('alloc_equal parts -2 -> 22023', $$SELECT dizhi_allocate_equal(100, -2)$$, '22023');
SELECT pg_temp.ck_err('alloc_equal scale 7 -> 22023', $$SELECT dizhi_allocate_equal(100, 3, 7)$$, '22023');
SELECT pg_temp.ck_err('alloc_equal Inf -> 22023', $$SELECT dizhi_allocate_equal('Infinity'::numeric, 3)$$, '22023');

\echo === T04 dizhi_round_half_even ===
SELECT pg_temp.ck('half_even 2.5 -> 2', dizhi_round_half_even(2.5)::text, '2');
SELECT pg_temp.ck('half_even 3.5 -> 4', dizhi_round_half_even(3.5)::text, '4');
SELECT pg_temp.ck('half_even -2.5 -> -2', dizhi_round_half_even(-2.5)::text, '-2');
SELECT pg_temp.ck('half_even -3.5 -> -4', dizhi_round_half_even(-3.5)::text, '-4');
SELECT pg_temp.ck('half_even 1.225 s=2 -> 1.22', dizhi_round_half_even(1.225, 2)::text, '1.22');
SELECT pg_temp.ck('half_even 1.235 s=2 -> 1.24', dizhi_round_half_even(1.235, 2)::text, '1.24');
SELECT pg_temp.ck('half_even 125 s=-1 -> 120', dizhi_round_half_even(125, -1)::text, '120');
SELECT pg_temp.ck('half_even 135 s=-1 -> 140', dizhi_round_half_even(135, -1)::text, '140');
SELECT pg_temp.ck('half_even 2.5000001 -> 3', dizhi_round_half_even(2.5000001, 0)::text, '3');
SELECT pg_temp.ck('half_even scale 12', dizhi_round_half_even(1.5, 12)::text, '1.500000000000');
SELECT pg_temp.ck('half_even NULL', dizhi_round_half_even(NULL)::text, NULL);
SELECT pg_temp.ck_err('half_even scale -7 -> 22023', $$SELECT dizhi_round_half_even(1.5, -7)$$, '22023');
SELECT pg_temp.ck_err('half_even scale 13 -> 22023', $$SELECT dizhi_round_half_even(1.5, 13)$$, '22023');
SELECT pg_temp.ck_err('half_even NaN -> 22023', $$SELECT dizhi_round_half_even('NaN'::numeric)$$, '22023');

\echo === T05 dizhi_round_tw_tax ===
SELECT pg_temp.ck('tw_tax 2.5 -> 3', dizhi_round_tw_tax(2.5)::text, '3');
SELECT pg_temp.ck('tw_tax -2.5 -> -3', dizhi_round_tw_tax(-2.5)::text, '-3');
SELECT pg_temp.ck('tw_tax 2.49999999 -> 2', dizhi_round_tw_tax(2.49999999)::text, '2');
SELECT pg_temp.ck('tw_tax -2.49999999 -> -2', dizhi_round_tw_tax(-2.49999999)::text, '-2');
SELECT pg_temp.ck('tw_tax 0 -> 0', dizhi_round_tw_tax(0)::text, '0');
SELECT pg_temp.ck('tw_tax NULL', dizhi_round_tw_tax(NULL)::text, NULL);
SELECT pg_temp.ck_err('tw_tax NaN -> 22023', $$SELECT dizhi_round_tw_tax('NaN'::numeric)$$, '22023');
SELECT pg_temp.ck_err('tw_tax overflow -> 22023', $$SELECT dizhi_round_tw_tax(999999999999999999999999::numeric)$$, '22023');

\echo === T06 dizhi_tw_vat_split ===
SELECT dizhi_tw_vat_split(1050) AS sample_vat_split;
SELECT pg_temp.ck('vat_split 105 gross', dizhi_tw_vat_split(105)->>'gross', '105');
SELECT pg_temp.ck('vat_split 105 net', dizhi_tw_vat_split(105)->>'net', '100');
SELECT pg_temp.ck('vat_split 105 tax', dizhi_tw_vat_split(105)->>'tax', '5');
SELECT pg_temp.ck('vat_split 105 rate', dizhi_tw_vat_split(105)->>'rate', '0.05');
SELECT pg_temp.ck('vat_split 100 net', dizhi_tw_vat_split(100)->>'net', '95');
SELECT pg_temp.ck('vat_split 100 tax', dizhi_tw_vat_split(100)->>'tax', '5');
SELECT pg_temp.ck('vat_split 0% tax', dizhi_tw_vat_split(100, 0)->>'tax', '0');
SELECT pg_temp.ck('vat_split -105 net', dizhi_tw_vat_split(-105)->>'net', '-100');
SELECT pg_temp.ck('vat_split -105 tax', dizhi_tw_vat_split(-105)->>'tax', '-5');
SELECT pg_temp.ck_true('vat_split net+tax=gross for 1..500',
  (SELECT bool_and(((dizhi_tw_vat_split(g)->>'net')::bigint + (dizhi_tw_vat_split(g)->>'tax')::bigint) = g)
   FROM generate_series(1, 500) g));
SELECT pg_temp.ck('vat_split NULL', dizhi_tw_vat_split(NULL)::text, NULL);
SELECT pg_temp.ck_err('vat_split neg rate -> 22023', $$SELECT dizhi_tw_vat_split(100, -0.05)$$, '22023');

\echo === T07 dizhi_tw_vat_add ===
SELECT pg_temp.ck('vat_add 100 gross', dizhi_tw_vat_add(100)->>'gross', '105');
SELECT pg_temp.ck('vat_add 100 tax', dizhi_tw_vat_add(100)->>'tax', '5');
SELECT pg_temp.ck('vat_add 100 net', dizhi_tw_vat_add(100)->>'net', '100');
SELECT pg_temp.ck('vat_add 10 tax (0.5->1)', dizhi_tw_vat_add(10)->>'tax', '1');
SELECT pg_temp.ck('vat_add 10 gross', dizhi_tw_vat_add(10)->>'gross', '11');
SELECT pg_temp.ck('vat_add custom 10%', dizhi_tw_vat_add(200, 0.10)->>'gross', '220');
SELECT pg_temp.ck('vat_add NULL', dizhi_tw_vat_add(NULL)::text, NULL);
SELECT pg_temp.ck_err('vat_add neg rate -> 22023', $$SELECT dizhi_tw_vat_add(100, -0.01)$$, '22023');

\echo === T08 dizhi_tiered_fee & T09 dizhi_effective_rate ===
SELECT pg_temp.ck('tiered 0', dizhi_tiered_fee(0, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])::text, '0.000000');
SELECT pg_temp.ck('tiered 500', dizhi_tiered_fee(500, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])::text, '5.000000');
SELECT pg_temp.ck('tiered 1000', dizhi_tiered_fee(1000, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])::text, '10.000000');
SELECT pg_temp.ck('tiered 3000', dizhi_tiered_fee(3000, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])::text, '50.000000');
SELECT pg_temp.ck('tiered 10000 open', dizhi_tiered_fee(10000, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])::text, '240.000000');
SELECT pg_temp.ck('tiered 10000 capped', dizhi_tiered_fee(10000, ARRAY[1000,5000], ARRAY[0.01,0.02])::text, '90.000000');
SELECT pg_temp.ck('eff_rate 0', dizhi_effective_rate(0, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])::text, '0.000000');
SELECT pg_temp.ck('eff_rate 10000 open', dizhi_effective_rate(10000, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])::text, '0.024000');
SELECT pg_temp.ck('eff_rate 10000 capped', dizhi_effective_rate(10000, ARRAY[1000,5000], ARRAY[0.01,0.02])::text, '0.009000');
SELECT pg_temp.ck('tiered NULL', dizhi_tiered_fee(NULL, ARRAY[1000], ARRAY[0.01])::text, NULL);
SELECT pg_temp.ck_err('tiered neg amount -> 22023', $$SELECT dizhi_tiered_fee(-1, ARRAY[1000], ARRAY[0.01])$$, '22023');
SELECT pg_temp.ck_err('tiered empty brackets -> 22023', $$SELECT dizhi_tiered_fee(100, ARRAY[]::numeric[], ARRAY[0.01])$$, '22023');
SELECT pg_temp.ck_err('tiered non-asc brackets -> 22023', $$SELECT dizhi_tiered_fee(100, ARRAY[5000,1000], ARRAY[0.01,0.02])$$, '22023');
SELECT pg_temp.ck_err('tiered dup brackets -> 22023', $$SELECT dizhi_tiered_fee(100, ARRAY[1000,1000], ARRAY[0.01,0.02])$$, '22023');
SELECT pg_temp.ck_err('tiered zero bracket -> 22023', $$SELECT dizhi_tiered_fee(100, ARRAY[0,1000], ARRAY[0.01,0.02])$$, '22023');
SELECT pg_temp.ck_err('tiered rate len mismatch -> 22023', $$SELECT dizhi_tiered_fee(100, ARRAY[1000,5000], ARRAY[0.01])$$, '22023');
SELECT pg_temp.ck_err('tiered neg rate -> 22023', $$SELECT dizhi_tiered_fee(100, ARRAY[1000], ARRAY[-0.01])$$, '22023');
SELECT pg_temp.ck_err('tiered NULL in brackets -> 22023', $$SELECT dizhi_tiered_fee(100, ARRAY[1000,NULL], ARRAY[0.01,0.02])$$, '22023');
SELECT pg_temp.ck_err('eff_rate neg amount -> 22023', $$SELECT dizhi_effective_rate(-1, ARRAY[1000], ARRAY[0.01])$$, '22023');

\echo === T10 dizhi_pmt ===
SELECT pg_temp.ck('pmt 0% rate', dizhi_pmt(12000, 0, 12)::text, '1000');
SELECT pg_temp.ck('pmt 0 principal', dizhi_pmt(0, 0.05, 12, 2)::text, '0.00');
SELECT pg_temp.ck('pmt 1M 2.4% 12m s=0', dizhi_pmt(1000000, 0.024, 12, 0)::text, '84421');
SELECT pg_temp.ck('pmt 1M 2.4% 12m s=2', dizhi_pmt(1000000, 0.024, 12, 2)::text, '84420.63');
SELECT pg_temp.ck('pmt NULL', dizhi_pmt(NULL, 0.024, 12)::text, NULL);
SELECT pg_temp.ck_err('pmt neg principal -> 22023', $$SELECT dizhi_pmt(-100, 0.05, 12)$$, '22023');
SELECT pg_temp.ck_err('pmt neg rate -> 22023', $$SELECT dizhi_pmt(100, -0.05, 12)$$, '22023');
SELECT pg_temp.ck_err('pmt periods 0 -> 22023', $$SELECT dizhi_pmt(100, 0.05, 0)$$, '22023');
SELECT pg_temp.ck_err('pmt scale 7 -> 22023', $$SELECT dizhi_pmt(100, 0.05, 12, 7)$$, '22023');

\echo === T11 dizhi_amortize_summary & dizhi_amortize_period ===
SELECT dizhi_amortize_summary(1000000, 0.024, 12, 0) AS sample_amortize_summary;
SELECT pg_temp.ck('amort_sum 1M 2.4% 12m pmt', dizhi_amortize_summary(1000000, 0.024, 12, 0)->>'pmt', '84421');
SELECT pg_temp.ck('amort_sum 1M 2.4% 12m periods', dizhi_amortize_summary(1000000, 0.024, 12, 0)->>'periods', '12');
SELECT pg_temp.ck_true('amort_sum total_payment - total_interest = principal',
  ((dizhi_amortize_summary(1000000, 0.024, 12, 0)->>'total_payment')::numeric
   - (dizhi_amortize_summary(1000000, 0.024, 12, 0)->>'total_interest')::numeric) = 1000000);
SELECT pg_temp.ck_true('amort_sum 0% rate exact principal',
  ((dizhi_amortize_summary(100, 0, 3, 0)->>'total_payment')::numeric = 100
   AND (dizhi_amortize_summary(100, 0, 3, 0)->>'total_interest')::numeric = 0
   AND (dizhi_amortize_summary(100, 0, 3, 0)->>'last_payment')::numeric = 34));
SELECT pg_temp.ck_true('amort_period LATERAL full schedule matches summary (scale=2)',
  (WITH sched AS (
     SELECT (dizhi_amortize_period(250000, 0.036, 24, k, 2)) AS j
     FROM generate_series(1, 24) k
   ), sumj AS (
     SELECT dizhi_amortize_summary(250000, 0.036, 24, 2) AS s
   )
   SELECT sum((j->>'principal')::numeric) = 250000.00
      AND sum((j->>'interest')::numeric) = (SELECT (s->>'total_interest')::numeric FROM sumj)
      AND sum((j->>'payment')::numeric) = (SELECT (s->>'total_payment')::numeric FROM sumj)
      AND (SELECT (j->>'end_balance')::numeric FROM sched WHERE (j->>'period')::int = 24) = 0.00
      AND (SELECT (j->>'payment')::numeric FROM sched WHERE (j->>'period')::int = 24) = (SELECT (s->>'last_payment')::numeric FROM sumj)
   FROM sched));
SELECT pg_temp.ck('amort_period NULL', dizhi_amortize_period(NULL, 0.024, 12, 1)::text, NULL);
SELECT pg_temp.ck_err('amort_period target 0 -> 22023', $$SELECT dizhi_amortize_period(100000, 0.024, 12, 0)$$, '22023');
SELECT pg_temp.ck_err('amort_period target 13 -> 22023', $$SELECT dizhi_amortize_period(100000, 0.024, 12, 13)$$, '22023');

\echo === T12 dizhi_npv ===
SELECT pg_temp.ck('npv 10%', dizhi_npv(0.10, ARRAY[-1000, 500, 600, 300])::text, '175.807663');
SELECT pg_temp.ck('npv 0%', dizhi_npv(0, ARRAY[-100, 60, 60])::text, '20.000000');
SELECT pg_temp.ck('npv -0.5', dizhi_npv(-0.5, ARRAY[-100, 50])::text, '0.000000');
SELECT pg_temp.ck('npv single cf', dizhi_npv(0.08, ARRAY[250.5])::text, '250.500000');
SELECT pg_temp.ck('npv NULL', dizhi_npv(NULL, ARRAY[100])::text, NULL);
SELECT pg_temp.ck_err('npv rate -1 -> 22023', $$SELECT dizhi_npv(-1, ARRAY[100])$$, '22023');
SELECT pg_temp.ck_err('npv rate -1.5 -> 22023', $$SELECT dizhi_npv(-1.5, ARRAY[100])$$, '22023');
SELECT pg_temp.ck_err('npv empty -> 22023', $$SELECT dizhi_npv(0.1, ARRAY[]::numeric[])$$, '22023');
SELECT pg_temp.ck_err('npv NULL elem -> 22023', $$SELECT dizhi_npv(0.1, ARRAY[100, NULL])$$, '22023');

\echo === T13 dizhi_cagr ===
SELECT pg_temp.ck('cagr 100->121 2y', dizhi_cagr(100, 121, 2)::text, '0.100000');
SELECT pg_temp.ck('cagr flat', dizhi_cagr(100, 100, 5)::text, '0.000000');
SELECT pg_temp.ck('cagr 100->200 2.5y', dizhi_cagr(100, 200, 2.5)::text, '0.319508');
SELECT pg_temp.ck('cagr neg growth', dizhi_cagr(200, 100, 1)::text, '-0.500000');
SELECT pg_temp.ck('cagr NULL', dizhi_cagr(NULL, 121, 2)::text, NULL);
SELECT pg_temp.ck_err('cagr begin 0 -> 22023', $$SELECT dizhi_cagr(0, 100, 2)$$, '22023');
SELECT pg_temp.ck_err('cagr end -1 -> 22023', $$SELECT dizhi_cagr(100, -1, 2)$$, '22023');
SELECT pg_temp.ck_err('cagr years 0 -> 22023', $$SELECT dizhi_cagr(100, 121, 0)$$, '22023');

\echo === T14 dizhi_tw_amount_upper ===
SELECT dizhi_tw_amount_upper(1234500) AS sample_tw_amount_upper;
SELECT pg_temp.ck('upper 0', dizhi_tw_amount_upper(0), '零元整');
SELECT pg_temp.ck('upper 1', dizhi_tw_amount_upper(1), '壹元整');
SELECT pg_temp.ck('upper 10', dizhi_tw_amount_upper(10), '壹拾元整');
SELECT pg_temp.ck('upper 11', dizhi_tw_amount_upper(11), '壹拾壹元整');
SELECT pg_temp.ck('upper 101', dizhi_tw_amount_upper(101), '壹佰零壹元整');
SELECT pg_temp.ck('upper 1005', dizhi_tw_amount_upper(1005), '壹仟零伍元整');
SELECT pg_temp.ck('upper 1010', dizhi_tw_amount_upper(1010), '壹仟零壹拾元整');
SELECT pg_temp.ck('upper 10000', dizhi_tw_amount_upper(10000), '壹萬元整');
SELECT pg_temp.ck('upper 10005', dizhi_tw_amount_upper(10005), '壹萬零伍元整');
SELECT pg_temp.ck('upper 101000', dizhi_tw_amount_upper(101000), '壹拾萬壹仟元整');
SELECT pg_temp.ck('upper 100100', dizhi_tw_amount_upper(100100), '壹拾萬零壹佰元整');
SELECT pg_temp.ck('upper 1234500', dizhi_tw_amount_upper(1234500), '壹佰貳拾參萬肆仟伍佰元整');
SELECT pg_temp.ck('upper 100000000', dizhi_tw_amount_upper(100000000), '壹億元整');
SELECT pg_temp.ck('upper 100000005', dizhi_tw_amount_upper(100000005), '壹億零伍元整');
SELECT pg_temp.ck('upper 100010000', dizhi_tw_amount_upper(100010000), '壹億零壹萬元整');
SELECT pg_temp.ck('upper 1000000000000', dizhi_tw_amount_upper(1000000000000), '壹兆元整');
SELECT pg_temp.ck('upper -105', dizhi_tw_amount_upper(-105), '負壹佰零伍元整');
SELECT pg_temp.ck('upper max', dizhi_tw_amount_upper(9999999999999999), '玖仟玖佰玖拾玖兆玖仟玖佰玖拾玖億玖仟玖佰玖拾玖萬玖仟玖佰玖拾玖元整');
SELECT pg_temp.ck('upper NULL', dizhi_tw_amount_upper(NULL), NULL);
SELECT pg_temp.ck_err('upper overflow + -> 22023', $$SELECT dizhi_tw_amount_upper(10000000000000000)$$, '22023');
SELECT pg_temp.ck_err('upper overflow - -> 22023', $$SELECT dizhi_tw_amount_upper(-10000000000000000)$$, '22023');

\echo === T15 dizhi_reconcile_diff ===
SELECT pg_temp.ck('reconcile exact MATCH', dizhi_reconcile_diff(100, 100)->>'status', 'MATCH');
SELECT pg_temp.ck('reconcile within tol MATCH', dizhi_reconcile_diff(100.00, 100.01, 0.01)->>'status', 'MATCH');
SELECT pg_temp.ck('reconcile within tol bool', dizhi_reconcile_diff(100.00, 100.01, 0.01)->>'within_tolerance', 'true');
SELECT pg_temp.ck('reconcile OVER', dizhi_reconcile_diff(100.00, 105.50, 0.01)->>'status', 'OVER');
SELECT pg_temp.ck('reconcile OVER diff', dizhi_reconcile_diff(100.00, 105.50, 0.01)->>'diff', '5.50');
SELECT pg_temp.ck('reconcile SHORT', dizhi_reconcile_diff(100.00, 95.25, 0)->>'status', 'SHORT');
SELECT pg_temp.ck('reconcile SHORT abs_diff', dizhi_reconcile_diff(100.00, 95.25, 0)->>'abs_diff', '4.75');
SELECT pg_temp.ck('reconcile NULL', dizhi_reconcile_diff(NULL, 100)::text, NULL);
SELECT pg_temp.ck_err('reconcile neg tol -> 22023', $$SELECT dizhi_reconcile_diff(100, 100, -0.01)$$, '22023');

\echo === T16 dizhi_prorate_days ===
SELECT pg_temp.ck('prorate 30000 10/30 s=0', dizhi_prorate_days(30000, 10, 30)::text, '10000');
SELECT pg_temp.ck('prorate 1000 10/30 s=2', dizhi_prorate_days(1000, 10, 30, 2)::text, '333.33');
SELECT pg_temp.ck('prorate 1000 20/30 s=2', dizhi_prorate_days(1000, 20, 30, 2)::text, '666.67');
SELECT pg_temp.ck('prorate 0 days', dizhi_prorate_days(1000, 0, 30, 0)::text, '0');
SELECT pg_temp.ck('prorate full period', dizhi_prorate_days(1234.56, 31, 31, 2)::text, '1234.56');
SELECT pg_temp.ck('prorate NULL', dizhi_prorate_days(NULL, 10, 30)::text, NULL);
SELECT pg_temp.ck_err('prorate neg used -> 22023', $$SELECT dizhi_prorate_days(1000, -1, 30)$$, '22023');
SELECT pg_temp.ck_err('prorate total 0 -> 22023', $$SELECT dizhi_prorate_days(1000, 1, 0)$$, '22023');
SELECT pg_temp.ck_err('prorate scale 7 -> 22023', $$SELECT dizhi_prorate_days(1000, 1, 30, 7)$$, '22023');

\echo === T17 Generated Column & Expression Index ===
CREATE TEMP TABLE invoices (
  id serial PRIMARY KEY,
  gross_amount bigint NOT NULL,
  vat_tax bigint GENERATED ALWAYS AS ((dizhi_tw_vat_split(gross_amount)->>'tax')::bigint) STORED,
  upper_text text GENERATED ALWAYS AS (dizhi_tw_amount_upper(gross_amount)) STORED
);
CREATE INDEX idx_invoices_upper ON invoices (dizhi_tw_amount_upper(gross_amount));
CREATE INDEX idx_invoices_vat_net ON invoices (((dizhi_tw_vat_split(gross_amount)->>'net')::bigint));
INSERT INTO invoices (gross_amount) VALUES (1050), (1234500), (10000);
SELECT pg_temp.ck('generated col vat_tax 1050', (SELECT vat_tax::text FROM invoices WHERE gross_amount = 1050), '50');
SELECT pg_temp.ck('generated col upper_text 1234500', (SELECT upper_text FROM invoices WHERE gross_amount = 1234500), '壹佰貳拾參萬肆仟伍佰元整');
SELECT pg_temp.ck('expression index created count', (SELECT count(*)::text FROM pg_indexes WHERE tablename = 'invoices' AND indexname LIKE 'idx_invoices_%'), '2');

\echo === SUMMARY ===
SELECT count(*) AS total_checks,
       count(*) FILTER (WHERE ok) AS passed,
       count(*) FILTER (WHERE NOT ok) AS failed
FROM chk;
SELECT id, item, got, expected FROM chk WHERE NOT ok ORDER BY id;

ROLLBACK;
