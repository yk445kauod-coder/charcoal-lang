# Bundled package API

Generated from `packages/*.cortex`. Every exported function is listed with its
arity; limits and error conventions are stated per package. Packages marked
**experimental** are thin/demo surfaces: they are useful, but their API and
behaviour may change without a migration note.

## `a2a` — agent — **stable**

a2a 0.1.0 — agent

Functions:
- `a2a_request(verb params id)`
- `a2a_http(endpoint payload token)`
- `a2a_agent_card(base_url token)`
- `a2a_text_part(text)`
- `a2a_message(role parts message_id)`
- `a2a_send(endpoint message context_id token)`
- `a2a_stream(endpoint message context_id token)`
- `a2a_get_task(endpoint task_id token)`
- `a2a_cancel_task(endpoint task_id token)`
- `a2a_result(response)`
- `a2a_task_state(result)`
- `a2a_task_text(result)`
- `a2a_history_text(result)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `aegis` — system — **beta**

aegis 0.1.0 — system

Functions:
- `aegis_backoff(attempt base factor cap)`
- `aegis_retry(handler attempts)`
- `aegis_circuit_new(threshold reset_ms)`
- `aegis_circuit_record(circuit success now)`
- `aegis_circuit_allow(circuit now)`
- `aegis_circuit_state(circuit)`
- `aegis_bulkhead(items limit)`
- `aegis_fallback(handler fallback)`
- `aegis_timeout(started budget now)`
- `aegis_jitter(milliseconds seed)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `ai_knn` — ai — **experimental**

ai_knn 0.2.0 — ai

Functions:
- `ai_knn_euclidean(a b)`
- `ai_knn_manhattan(a b)`
- `ai_knn_nearest(train_x train_y query)`
- `ai_knn_vote(labels)`
- `ai_knn_classify(train_x train_y query k)`
- `ai_knn_accuracy(train_x train_y test_x test_y k)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `ai_linear` — ai — **experimental**

ai_linear 0.2.0 — ai

Functions:
- `ai_linear_mean(xs)`
- `ai_linear_fit(xs ys)`
- `ai_linear_predict(model x)`
- `ai_linear_predict_all(model xs)`
- `ai_linear_mse(model xs ys)`
- `ai_linear_r2(model xs ys)`
- `ai_linear_train(xs ys lr epochs)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `ai_metrics` — ai — **experimental**

ai_metrics 0.2.0 — ai

Functions:
- `ai_metrics_accuracy(predicted actual)`
- `ai_metrics_confusion(predicted actual positive)`
- `ai_metrics_precision(predicted actual positive)`
- `ai_metrics_recall(predicted actual positive)`
- `ai_metrics_f1(predicted actual positive)`
- `ai_metrics_mse(predicted actual)`
- `ai_metrics_mae(predicted actual)`
- `ai_metrics_rmse(predicted actual)`
- `ai_metrics_r2(predicted actual)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `ai_nlp` — ai — **experimental**

ai_nlp 0.2.0 — ai

Functions:
- `ai_nlp_tokenize(text)`
- `ai_nlp_word_counts(text)`
- `ai_nlp_vocabulary(text)`
- `ai_nlp_bag_of_words(text vocab)`
- `ai_nlp_term_frequency(text)`
- `ai_nlp_dot(a b)`
- `ai_nlp_norm(v)`
- `ai_nlp_cosine_texts(a b)`
- `ai_nlp_jaccard(a b)`
- `ai_nlp_most_common(text)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `ai_vector` — ai — **experimental**

ai_vector 0.2.0 — ai

Functions:
- `ai_vector_dot(a b)`
- `ai_vector_add(a b)`
- `ai_vector_sub(a b)`
- `ai_vector_scale(v k)`
- `ai_vector_norm(v)`
- `ai_vector_normalize_vector(v)`
- `ai_vector_euclidean(a b)`
- `ai_vector_manhattan(a b)`
- `ai_vector_cosine(a b)`
- `ai_vector_mean(v)`
- `ai_vector_softmax(xs)`
- `ai_vector_argmax(xs)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `algo_search` — algo — **beta**

algo_search 0.1.0 — algo

Functions:
- `algo_search_linear_search(xs target)`
- `algo_search_binary_search(xs target)`
- `algo_search_bubble_sort(xs)`
- `algo_search_selection_sort(xs)`
- `algo_search_insertion_sort(xs)`
- `algo_search_quick_sort(xs)`
- `algo_search_merge_sort(xs)`
- `algo_search_factorial(n)`
- `algo_search_fib(n)`
- `algo_search_gcd(a b)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `algorithms` — computer-science — **beta**

algorithms 0.1.0 — computer-science

Functions:
- `algorithms_merge_sort(items)`
- `algorithms_quick_sort(items)`
- `algorithms_binary_search(items target)`
- `algorithms_bfs(graph start)`
- `algorithms_dfs(graph start)`
- `algorithms_dfs_visit(graph node seen order)`
- `algorithms_topological(graph)`
- `algorithms_lcs(left right)`
- `algorithms_edit_distance(left right)`
- `algorithms_knapsack(weights values capacity)`
- `algorithms_kmp_search(text pattern)`
- `algorithms_union_find(n)`
- `algorithms_union_find_find(parent node)`
- `algorithms_union_find_union(parent left right)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `almanac` — time — **stable**

almanac 0.1.0 — time

Functions:
- `almanac_is_leap(year)`
- `almanac_days_in_month(year month)`
- `almanac_validate(year month day)`
- `almanac_to_jdn(year month day)`
- `almanac_from_jdn(jdn)`
- `almanac_day_of_week(year month day)`
- `almanac_add_days(year month day count)`
- `almanac_diff_days(first second)`
- `almanac_business_days(year month day count)`
- `almanac_month_grid(year month)`
- `almanac_pad2(value)`
- `almanac_format_date(year month day)`
- `almanac_parse_date(text)`
- `almanac_easter(year)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `argus` — tooling — **stable**

argus 0.1.0 — tooling

Functions:
- `argus_parse(arguments spec)`
- `argus_flag(result name)`
- `argus_has(result name)`
- `argus_positional(result)`
- `argus_errors(result)`
- `argus_require(result names)`
- `argus_usage(program spec)`
- `argus_split_command(command)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `auth` — security — **stable**

auth 0.1.0 — security

Functions:
- `auth_b64url_encode(text)`
- `auth_b64url_decode(text)`
- `auth_json_b64(value)`
- `auth_hmac_b64(secret message)`
- `auth_jwt_sign(claims secret)`
- `auth_jwt_decode(token)`
- `auth_jwt_header(token)`
- `auth_claim_time(claims name fallback)`
- `auth_audience_matches(audience expected)`
- `auth_jwt_verify(token secret options)`
- `auth_random_hex(count)`
- `auth_pkce_verifier()`
- `auth_pkce_challenge(verifier)`
- `auth_pkce_pair()`
- `auth_query(params)`
- `auth_oauth2_authorize_url(config state)`
- `auth_oauth2_token_body(config code verifier)`
- `auth_oauth2_token_request(config code verifier)`
- `auth_cookie_name(name)`
- `auth_cookie_value(value)`
- `auth_cookie_set(name value options)`
- `auth_cookie_parse(header)`
- `auth_csrf_token()`
- `auth_csrf_verify(expected actual)`
- `auth_basic_header(user password)`
- `auth_bearer_header(token)`
- `auth_pbkdf2(password salt iterations)`
- `auth_password_hash(password)`
- `auth_password_verify(password encoded)`
- `auth_has_role(roles required)`
- `auth_rbac_allow(roles policy action)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `benchmark` — tooling — **beta**

benchmark 0.1.0 — tooling

Functions:
- `benchmark_run(handler iterations)`
- `benchmark_warmup(handler iterations)`
- `benchmark_compare(first second iterations)`
- `benchmark_report(result)`
- `benchmark_throughput(result units)`
- `benchmark_median(samples)`
- `benchmark_percentile(samples percent)`
- `benchmark_samples(handler iterations runs)`
- `benchmark_assert(result max_ms)`
- `benchmark_score(result budget_ms)`
- `benchmark_format_ms(milliseconds)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `blueprint` — validate — **experimental**

blueprint 0.1.0 — validate

Functions:
- `blueprint_type_of(value)`
- `blueprint_validate(schema value)`
- `blueprint_is_valid(schema value)`
- `blueprint_errors(schema value)`
- `blueprint_object(properties)`
- `blueprint_array(items)`
- `blueprint_required(fields)`
- `blueprint_enum(values)`
- `blueprint_merge(first second)`
- `blueprint_defaults(schema value)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `cache` — data — **beta**

cache 0.1.0 — data

Functions:
- `cache_new(max_entries)`
- `cache_touch(cache key)`
- `cache_evict(cache)`
- `cache_set(cache key value ttl_ms)`
- `cache_get(cache key)`
- `cache_delete(cache key)`
- `cache_clear(cache)`
- `cache_size(cache)`
- `cache_memoize(cache key ttl_ms compute)`
- `cache_rate_limit(cache key limit window_ms)`
- `cache_lock_acquire(cache key owner ttl_ms)`
- `cache_lock_release(cache key owner)`
- `cache_lock_refresh(cache key owner ttl_ms)`
- `cache_stats(cache)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `cadenza` — creative — **experimental**

cadenza 0.1.0 — creative

Functions:
- `cadenza_note_to_midi(note)`
- `cadenza_midi_to_note(midi)`
- `cadenza_transpose(note semitones)`
- `cadenza_interval(first second)`
- `cadenza_scale(root mode)`
- `cadenza_chord(root quality)`
- `cadenza_progression(root degrees)`
- `cadenza_frequency(note)`
- `cadenza_is_minor(chord)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `chart` — graphics — **experimental**

chart 0.1.0 — graphics

Functions:
- `chart_bounds(xs)`
- `chart_axes(x y w h r g b a)`
- `chart_line(xs x y w h r g b a)`
- `chart_bar(xs x y w h r g b a)`
- `chart_scatter(xs ys x y w h r g b a)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `crypto_caesar` — crypto — **experimental**

crypto_caesar 0.1.0 — crypto

Functions:
- `crypto_caesar_caesar(text shift)`
- `crypto_caesar_caesar_decode(text shift)`
- `crypto_caesar_xor_cipher(text key)`
- `crypto_caesar_xor_decode(text key)`
- `crypto_caesar_checksum(text)`
- `crypto_caesar_hash_simple(text)`
- `crypto_caesar_rot13(text)`
- `crypto_caesar_rot13_decode(text)`
- `crypto_caesar_base36(n)`
- `crypto_caesar_from_base36(text)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `data_list` — data — **experimental**

data_list 0.1.0 — data

Functions:
- `data_list_head(xs)`
- `data_list_tail(xs)`
- `data_list_take_n(xs n)`
- `data_list_drop_n(xs n)`
- `data_list_chunk_n(xs n)`
- `data_list_flatten(xs)`
- `data_list_zip(xs ys)`
- `data_list_enumerate(xs)`
- `data_list_keys(d)`
- `data_list_values(d)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `db` — data — **stable**

db 0.1.0 — data

Functions:
- `db_table(name columns)`
- `db_insert(table row)`
- `db_select(table predicate)`
- `db_limit(table count)`
- `db_csv_escape(value)`
- `db_csv_rows(text)`
- `db_sort(table column descending)`
- `db_compare(left right)`
- `db_join(left right left_key right_key)`
- `db_group_count(table column)`
- `db_update(table predicate changes)`
- `db_delete(table predicate)`
- `db_schema_sql(table)`
- `db_to_csv(table)`
- `db_from_csv(name text)`
- `db_count(table)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `design` — design — **stable**

design 0.1.0 — design

Functions:
- `design_hex_value(color)`
- `design_luminance(color)`
- `design_contrast_ratio(foreground background)`
- `design_accessible(foreground background large)`
- `design_spacing(scale)`
- `design_tokens(primary)`
- `design_theme(name primary background text)`
- `design_grid(columns gap width)`
- `design_breakpoint(width)`
- `design_focus_ring(color width)`
- `design_animation(duration easing)`
- `design_palette(base)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `distributed` — data — **beta**

distributed 0.1.0 — data

Functions:
- `distributed_queue(name retries)`
- `distributed_enqueue(queue payload)`
- `distributed_dequeue(queue)`
- `distributed_ack(queue message)`
- `distributed_nack(queue message error)`
- `distributed_worker(queue handler limit)`
- `distributed_dead_letters(queue)`
- `distributed_requeue_dead(queue)`
- `distributed_stats(queue)`
- `distributed_publish_http(url payload)`
- `distributed_retry_delay(attempts base)`
- `distributed_idempotency_key(prefix payload)`
- `distributed_dedupe(seen key)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `docs` — tooling — **experimental**

docs 0.1.0 — tooling

Functions:
- `docs_extract_functions(source)`
- `docs_signature(name params)`
- `docs_generate(source title)`
- `docs_toc(source)`
- `docs_readme(name description source install)`
- `docs_function_names(source)`
- `docs_missing_docs(source)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `echo` — scientific — **experimental**

echo 0.1.0 — scientific

Functions:
- `echo_note_to_midi(note)`
- `echo_note_frequency(note)`
- `echo_midi_to_freq(midi)`
- `echo_freq_to_midi(frequency)`
- `echo_db_to_gain(decibels)`
- `echo_gain_to_db(gain)`
- `echo_u32le(value)`
- `echo_u16le(value)`
- `echo_wav_header(sample_count sample_rate channels)`
- `echo_clip(sample)`
- `echo_pan(left right position)`
- `echo_envelope(time attack decay sustain release duration)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `encoding_hex` — encoding — **experimental**

encoding_hex 0.1.0 — encoding

Functions:
- `encoding_hex_hex_encode(s)`
- `encoding_hex_hex_decode(s)`
- `encoding_hex_base64_encode(s)`
- `encoding_hex_base64_decode(s)`
- `encoding_hex_url_encode(s)`
- `encoding_hex_url_decode(s)`
- `encoding_hex_html_escape(s)`
- `encoding_hex_html_unescape(s)`
- `encoding_hex_json_escape(s)`
- `encoding_hex_json_unescape(s)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `finance_basic` — finance — **stable**

finance_basic 0.1.0 — finance

Functions:
- `finance_basic_percent(part whole)`
- `finance_basic_percent_of(whole p)`
- `finance_basic_compound(principal rate years)`
- `finance_basic_simple_interest(principal rate years)`
- `finance_basic_discount(price p)`
- `finance_basic_tax(price rate)`
- `finance_basic_profit(revenue cost)`
- `finance_basic_margin(profit revenue)`
- `finance_basic_loan_payment(principal rate months)`
- `finance_basic_future_value(present rate years)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `game_grid` — game — **experimental**

game_grid 0.1.0 — game

Functions:
- `game_grid_grid_new(rows cols value)`
- `game_grid_grid_get(grid row col)`
- `game_grid_grid_set(grid row col value)`
- `game_grid_grid_in_bounds(grid row col)`
- `game_grid_grid_neighbors(grid row col)`
- `game_grid_manhattan(a b)`
- `game_grid_dice(sides)`
- `game_grid_shuffle(xs)`
- `game_grid_score(hits)`
- `game_grid_winner(scores)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `gauge` — scientific — **stable**

gauge 0.1.0 — scientific

Functions:
- `gauge_length(value source target)`
- `gauge_mass(value source target)`
- `gauge_temperature(value source target)`
- `gauge_speed(value source target)`
- `gauge_convert(value source target)`
- `gauge_bytes(value)`
- `gauge_parse_bytes(text)`
- `gauge_format(value unit)`
- `gauge_speed_ms(value)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `geo` — scientific — **beta**

geo 0.1.0 — scientific

Functions:
- `geo_radians(degrees)`
- `geo_degrees(radians)`
- `geo_haversine(lat1 lon1 lat2 lon2)`
- `geo_bearing(lat1 lon1 lat2 lon2)`
- `geo_destination(lat lon bearing distance_km)`
- `geo_bbox(points)`
- `geo_point_in_polygon(point polygon)`
- `geo_geohash_encode(lat lon precision)`
- `geo_geohash_decode(hash)`
- `geo_geojson_feature(lat lon properties)`
- `geo_geojson_collection(features)`
- `geo_parse_point(text)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `geometry_plane` — geometry — **experimental**

geometry_plane 0.1.0 — geometry

Functions:
- `geometry_plane_area_rect(w h)`
- `geometry_plane_perimeter_rect(w h)`
- `geometry_plane_area_circle(r)`
- `geometry_plane_circumference(r)`
- `geometry_plane_area_triangle(b h)`
- `geometry_plane_distance(x1 y1 x2 y2)`
- `geometry_plane_midpoint(x1 y1 x2 y2)`
- `geometry_plane_slope(x1 y1 x2 y2)`
- `geometry_plane_hypotenuse(a b)`
- `geometry_plane_normalize_angle(a)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `graph` — data — **beta**

graph 0.1.0 — data

Functions:
- `graph_new(directed)`
- `graph_add_node(g id attrs)`
- `graph_add_edge(g source target weight attrs)`
- `graph_nodes(g)`
- `graph_edges(g)`
- `graph_has_node(g id)`
- `graph_neighbors(g id)`
- `graph_in_neighbors(g id)`
- `graph_weight(g source target)`
- `graph_bfs(g start)`
- `graph_dfs(g start)`
- `graph_dfs_visit(g node seen order)`
- `graph_shortest_path(g start end)`
- `graph_components(g)`
- `graph_topological_sort(g)`
- `graph_has_cycle(g)`
- `graph_degree(g id)`
- `graph_degrees(g)`
- `graph_pagerank(g damping iterations)`
- `graph_xml_escape(text)`
- `graph_dot(g)`
- `graph_from_dot(text)`
- `graph_svg(g width height)`
- `graph_to_json(g)`
- `graph_from_json(text)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `graphql` — web — **experimental**

graphql 0.1.0 — web

Functions:
- `graphql_headers(token)`
- `graphql_request(endpoint query variables token)`
- `graphql_query(endpoint query variables token)`
- `graphql_mutation(endpoint mutation variables token)`
- `graphql_introspection(endpoint token)`
- `graphql_operation(name kind fields variables)`
- `graphql_error_messages(result)`
- `graphql_field(path)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `guardrails` — agent — **stable**

guardrails 0.1.0 — agent

Functions:
- `guard_injection(text)`
- `guard_pii(text)`
- `guard_denylist(text terms)`
- `guard_allowlist(text terms)`
- `guard_moderation(text)`
- `guard_prompt(text deny allow)`
- `guard_json(text)`
- `guard_required(value fields)`
- `guard_output(text schema)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `harness` — agent — **stable**

harness 0.1.0 — agent

Functions:
- `harness_root(root)`
- `harness_safe_id(id)`
- `harness_session_path(root id)`
- `harness_session_new(root id goal)`
- `harness_session_load(root id)`
- `harness_session_save(root id session)`
- `harness_session_append(root id role content)`
- `harness_session_resume(root id)`
- `harness_estimate_tokens(text)`
- `harness_message_tokens(messages)`
- `harness_within_budget(messages max_tokens)`
- `harness_compact(messages max_tokens)`
- `harness_approval(policy action)`
- `harness_approval_allowed(policy action)`
- `harness_walk(root rel out)`
- `harness_snapshot(root label)`
- `harness_snapshot_load(root label)`
- `harness_diff(before after)`
- `harness_diff_snapshots(root before after)`
- `harness_rollback(root label)`
- `harness_event_append(root event)`
- `harness_events(root)`
- `harness_subagent_dir(root id)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `helix` — scientific — **experimental**

helix 0.1.0 — scientific

Functions:
- `helix_complement(dna)`
- `helix_transcribe(dna)`
- `helix_reverse_complement(dna)`
- `helix_gc_content(dna)`
- `helix_codon_table()`
- `helix_codon(sequence)`
- `helix_translate(dna)`
- `helix_validate_dna(dna)`
- `helix_hamming(first second)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `hpc` — scientific — **beta**

hpc 0.1.0 — scientific

Functions:
- `hpc_chunk(items size)`
- `hpc_map(items mapper)`
- `hpc_reduce(items reducer initial)`
- `hpc_map_reduce(items mapper reducer initial)`
- `hpc_allreduce(values operation)`
- `hpc_broadcast(value ranks)`
- `hpc_schedule(tasks workers)`
- `hpc_checkpoint(state)`
- `hpc_restore(checkpoint)`
- `hpc_benchmark(handler iterations)`
- `hpc_rank(index size)`
- `hpc_partition(items ranks)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `httpclient` — web — **stable**

httpclient 0.1.0 — web

Functions:
- `httpclient_session()`
- `httpclient_safe_token(text label)`
- `httpclient_safe_value(text label)`
- `httpclient_http_date(text)`
- `httpclient_set_header(session name value)`
- `httpclient_set_basic(session user password)`
- `httpclient_set_bearer(session token)`
- `httpclient_set_cookie(session name value)`
- `httpclient_cookie_header(session)`
- `httpclient_header(headers name)`
- `httpclient_store_cookies(session response)`
- `httpclient_request(session verb url body extra_headers)`
- `httpclient_get(session url)`
- `httpclient_post(session url body)`
- `httpclient_post_json(session url value)`
- `httpclient_put_json(session url value)`
- `httpclient_delete(session url)`
- `httpclient_json(response)`
- `httpclient_form(fields)`
- `httpclient_multipart(fields files)`
- `httpclient_post_form(session url fields)`
- `httpclient_post_multipart(session url fields files)`
- `httpclient_ok(response)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `impulse` — scientific — **experimental**

impulse 0.1.0 — scientific

Functions:
- `impulse_velocity(distance time)`
- `impulse_acceleration(initial final time)`
- `impulse_projectile(speed angle)`
- `impulse_kinetic_energy(mass velocity)`
- `impulse_potential_energy(mass height)`
- `impulse_force(mass acceleration)`
- `impulse_momentum(mass velocity)`
- `impulse_work(force distance)`
- `impulse_power(work time)`
- `impulse_escape_velocity(mass radius)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `io_text` — io — **stable**

io_text 0.1.0 — io

Functions:
- `io_text_lines(text)`
- `io_text_words(text)`
- `io_text_split_lines(text)`
- `io_text_join_lines(xs)`
- `io_text_csv_escape(value)`
- `io_text_csv_row(xs)`
- `io_text_csv_parse(line)`
- `io_text_tsv_row(xs)`
- `io_text_tsv_parse(line)`
- `io_text_trim_lines(xs)`
- `io_text_indent(text n)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `json` — package — **experimental**

json 0.1.0 — quoted JSON string helper (native json_escape).

Functions:
- `json_string(text)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `kafka` — data — **beta**

kafka 0.1.0 — data

Functions:
- `kafka_config(base_url topic)`
- `kafka_url(config path)`
- `kafka_json_headers()`
- `kafka_produce(config records)`
- `kafka_produce_one(config key value)`
- `kafka_produce_json(config key value)`
- `kafka_consumer_create(config group instance format)`
- `kafka_consumer_subscribe(config group instance topics)`
- `kafka_consumer_poll(config group instance timeout_ms)`
- `kafka_records(payload)`
- `kafka_consumer_commit(config group instance offsets)`
- `kafka_consumer_delete(config group instance)`
- `kafka_topics(config)`
- `kafka_health(config)`
- `kafka_offsets_from(response)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `kairos` — automation — **beta**

kairos 0.1.0 — automation

Functions:
- `kairos_new(name)`
- `kairos_every(scheduler name interval handler)`
- `kairos_due(scheduler now)`
- `kairos_tick(scheduler now)`
- `kairos_parse_interval(text)`
- `kairos_format_interval(seconds)`
- `kairos_field_matches(field value)`
- `kairos_cron_matches(expression minute hour day month weekday)`
- `kairos_remove(scheduler name)`
- `kairos_count(scheduler)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `keystone` — system — **beta**

keystone 0.1.0 — system

Functions:
- `keystone_new()`
- `keystone_set(config key value)`
- `keystone_get(config key default)`
- `keystone_has(config key)`
- `keystone_merge(base override)`
- `keystone_unset(config key)`
- `keystone_from_pairs(pairs)`
- `keystone_flatten(config prefix)`
- `keystone_to_env(config prefix)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `lens` — graphics — **stable**

lens 0.1.0 — graphics

Functions:
- `lens_byte(hex index)`
- `lens_base64_hex(hex)`
- `lens_hex_value(color)`
- `lens_u16be(hex index)`
- `lens_u16le(hex index)`
- `lens_u32be(hex index)`
- `lens_u32le(hex index)`
- `lens_png_size(hex)`
- `lens_gif_size(hex)`
- `lens_bmp_size(hex)`
- `lens_jpeg_size(hex)`
- `lens_fit(width height max_width max_height)`
- `lens_cover(width height max_width max_height)`
- `lens_crop_box(width height x y crop_width crop_height)`
- `lens_aspect(width height)`
- `lens_data_uri(mime hex)`
- `lens_xml_escape(text)`
- `lens_svg_placeholder(width height color)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `list_basic` — list — **experimental**

list_basic 0.1.0 — list

Functions:
- `list_basic_push(xs v)`
- `list_basic_pop(xs)`
- `list_basic_first(xs)`
- `list_basic_last(xs)`
- `list_basic_slice(xs a b)`
- `list_basic_reverse(xs)`
- `list_basic_sort(xs)`
- `list_basic_contains(xs v)`
- `list_basic_index_of(xs v)`
- `list_basic_unique(xs)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `llm_providers` — agent — **stable**

llm_providers 0.1.0 — agent

Functions:
- `llm_openai_body(model messages max_tokens temperature)`
- `llm_anthropic_body(model messages max_tokens system temperature)`
- `llm_cohere_body(model messages max_tokens temperature)`
- `llm_gemini_body(messages max_tokens temperature system)`
- `llm_openai_parse(response)`
- `llm_anthropic_parse(response)`
- `llm_cohere_parse(response)`
- `llm_gemini_parse(response)`
- `llm_http_post(url headers body)`
- `llm_openai_chat(api_key model messages options)`
- `llm_mistral_chat(api_key model messages options)`
- `llm_anthropic_chat(api_key model messages options)`
- `llm_cohere_chat(api_key model messages options)`
- `llm_gemini_chat(api_key model messages options)`
- `llm_vertex_chat(access_token project location model messages options)`
- `llm_chat(provider api_key model messages options)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `markdown` — text — **stable**

markdown 0.1.0 — text

Functions:
- `markdown_slug(text)`
- `markdown_safe_url(url)`
- `markdown_inline(text)`
- `markdown_is_heading(line)`
- `markdown_heading(level text)`
- `markdown_render(text)`
- `markdown_cells(line)`
- `markdown_table(lines start)`
- `markdown_toc(text)`
- `markdown_toc_html(text)`
- `markdown_strip(text)`
- `markdown_render_document(title body)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `math_basic` — math — **experimental**

math_basic 0.1.0 — math

Functions:
- `math_basic_add(a b)`
- `math_basic_sub(a b)`
- `math_basic_mul(a b)`
- `math_basic_div(a b)`
- `math_basic_mod(a b)`
- `math_basic_abs(a)`
- `math_basic_min(a b)`
- `math_basic_max(a b)`
- `math_basic_sqrt(a)`
- `math_basic_clamp(a low high)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `mathx` — package — **experimental**

mathx 0.1.0 — vectors, numbers and small statistics helpers.

Functions:
- `sum(values)`
- `average(values)`
- `square(n)`
- `clamp(value low high)`
- `max_of(values)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `matrix_basic` — matrix — **beta**

matrix_basic 0.1.0 — matrix

Functions:
- `matrix_basic_rows(m)`
- `matrix_basic_cols(m)`
- `matrix_basic_get(m r c)`
- `matrix_basic_set(m r c v)`
- `matrix_basic_transpose(m)`
- `matrix_basic_identity(n)`
- `matrix_basic_rect(m)`
- `matrix_basic_add(a b)`
- `matrix_basic_scale(m k)`
- `matrix_basic_dot(a b)`
- `matrix_basic_multiply(a b)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `matrix_stats` — matrix — **beta**

matrix_stats 0.2.0 — matrix

Functions:
- `matrix_stats_rows(m)`
- `matrix_stats_cols(m)`
- `matrix_stats_get(m r c)`
- `matrix_stats_set(m r c v)`
- `matrix_stats_transpose(m)`
- `matrix_stats_identity(n)`
- `matrix_stats_add(a b)`
- `matrix_stats_scale(m k)`
- `matrix_stats_dot(a b)`
- `matrix_stats_multiply(a b)`
- `matrix_stats_sum(m)`
- `matrix_stats_mean(m)`
- `matrix_stats_row_sums(m)`
- `matrix_stats_col_sums(m)`
- `matrix_stats_trace(m)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `matrix_transform` — matrix — **beta**

matrix_transform 0.2.0 — matrix

Functions:
- `matrix_transform_rows(m)`
- `matrix_transform_cols(m)`
- `matrix_transform_get(m r c)`
- `matrix_transform_set(m r c v)`
- `matrix_transform_transpose(m)`
- `matrix_transform_identity(n)`
- `matrix_transform_add(a b)`
- `matrix_transform_scale(m k)`
- `matrix_transform_dot(a b)`
- `matrix_transform_multiply(a b)`
- `matrix_transform_rotation(angle)`
- `matrix_transform_scaling(sx sy)`
- `matrix_transform_translation(tx ty)`
- `matrix_transform_apply(m v)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `mcp` — agent — **beta**

mcp 0.1.0 — agent

Functions:
- `mcp_request(verb params id)`
- `mcp_notification(verb params)`
- `mcp_response(id result)`
- `mcp_error(id code message data)`
- `mcp_http(endpoint payload session)`
- `mcp_initialize(endpoint client version session)`
- `mcp_initialized(endpoint session)`
- `mcp_list_tools(endpoint session)`
- `mcp_call_tool(endpoint name arguments session)`
- `mcp_list_resources(endpoint session)`
- `mcp_read_resource(endpoint uri session)`
- `mcp_list_prompts(endpoint session)`
- `mcp_get_prompt(endpoint name arguments session)`
- `mcp_result(response)`
- `mcp_errors(response)`
- `mcp_tool_text(result)`
- `mcp_tool_json(result)`
- `mcp_tool_names(result)`
- `mcp_resource_uris(result)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `mermaid` — visualization — **experimental**

mermaid 0.1.0 — visualization

Functions:
- `mermaid_escape(text)`
- `mermaid_flowchart(nodes edges direction)`
- `mermaid_sequence(participants messages)`
- `mermaid_class(classes relations)`
- `mermaid_er(entities relations)`
- `mermaid_state(transitions)`
- `mermaid_gantt(title tasks)`
- `mermaid_pie(title values)`
- `mermaid_mindmap(root branches)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `metamorph` — computer-science — **experimental**

metamorph 0.1.0 — computer-science

Functions:
- `metamorph_new(initial)`
- `metamorph_add(machine source event target guard)`
- `metamorph_find(machine event)`
- `metamorph_can(machine event)`
- `metamorph_fire(machine event)`
- `metamorph_available(machine)`
- `metamorph_path(machine events)`
- `metamorph_is_final(machine finals)`
- `metamorph_reset(machine initial)`
- `metamorph_to_dot(machine)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `metrics` — observability — **beta**

metrics 0.1.0 — observability

Functions:
- `metrics_registry()`
- `metrics_register(reg name kind help buckets)`
- `metrics_counter(reg name help)`
- `metrics_gauge(reg name help)`
- `metrics_histogram(reg name help buckets)`
- `metrics_label_key(labels)`
- `metrics_inc(metric labels delta)`
- `metrics_set(metric labels value)`
- `metrics_observe(metric labels value)`
- `metrics_render_value(name kind key value)`
- `metrics_render_histogram(name key entry buckets)`
- `metrics_render(reg)`
- `metrics_sentry_event(level message extra)`
- `metrics_summary(reg)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `models` — validate — **stable**

models 0.1.0 — validate

Functions:
- `models_schema(fields)`
- `models_schema_with(fields extra)`
- `models_error(path message)`
- `models_join(path key)`
- `models_index(path index)`
- `models_is_int(value)`
- `models_is_number(value)`
- `models_int(value coerce)`
- `models_float(value coerce)`
- `models_bool(value coerce)`
- `models_str(value coerce)`
- `models_coerce(scalar value coerce)`
- `models_constraints(spec value path)`
- `models_validate_value(spec value path)`
- `models_validate(schema data)`
- `models_validate_at(schema data prefix)`
- `models_validate_json(schema text)`
- `models_dump(model)`
- `models_dump_json(model)`
- `models_error_summary(result)`
- `models_json_type(spec)`
- `models_json_field(spec)`
- `models_json_properties(fields)`
- `models_json_required(fields)`
- `models_json_schema(schema)`
- `models_env_name(prefix key)`
- `models_settings(schema prefix file)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `nlp` — ai — **stable**

nlp 0.1.0 — ai

Functions:
- `nlp_is_mark(ch)`
- `nlp_is_word(ch)`
- `nlp_tokens(text)`
- `nlp_words(text)`
- `nlp_normalize(text)`
- `nlp_sentences(text)`
- `nlp_stopwords(lang)`
- `nlp_remove_stopwords(words lang)`
- `nlp_stem(word)`
- `nlp_stems(words)`
- `nlp_ngrams(words n)`
- `nlp_word_counts(words)`
- `nlp_tf(words)`
- `nlp_tfidf(docs)`
- `nlp_cosine(left right)`
- `nlp_sentiment_lexicon()`
- `nlp_sentiment(text)`
- `nlp_language(text)`
- `nlp_compare_count(left right)`
- `nlp_compare_score(left right)`
- `nlp_keywords(text limit)`
- `nlp_nb_train(docs labels)`
- `nlp_nb_predict(model text)`
- `nlp_topic_terms(docs limit)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `nova` — scientific — **experimental**

nova 0.1.0 — scientific

Functions:
- `nova_julian_day(year month day)`
- `nova_moon_name(phase)`
- `nova_moon_phase(year month day)`
- `nova_zodiac(month day)`
- `nova_sun_declination(day_of_year)`
- `nova_day_length(latitude day_of_year)`
- `nova_planet_gravity(planet)`
- `nova_escape_velocity(mass radius)`
- `nova_au_to_km(astronomical_units)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `pdf` — documents — **stable**

pdf 0.1.0 — documents

Functions:
- `pdf_utf8_len(text)`
- `pdf_escape(text)`
- `pdf_text(content x y size)`
- `pdf_text_page(lines)`
- `pdf_document(title lines)`
- `pdf_save(path title lines)`
- `pdf_size(document)`
- `pdf_is_pdf(document)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `polyglot` — text — **beta**

polyglot 0.1.0 — text

Functions:
- `polyglot_catalog(entries)`
- `polyglot_translate(catalog locale key params)`
- `polyglot_plural(count one other)`
- `polyglot_is_rtl(locale)`
- `polyglot_direction(locale)`
- `polyglot_format_number(value locale)`
- `polyglot_locales(catalog)`
- `polyglot_missing(catalog locale expected)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `prism` — graphics — **beta**

prism 0.1.0 — graphics

Functions:
- `prism_hex_digit(value)`
- `prism_clamp(value)`
- `prism_parse(hex)`
- `prism_hex(red green blue)`
- `prism_hsl(hex)`
- `prism_from_hsl(hue saturation lightness)`
- `prism_mix(first second ratio)`
- `prism_lighten(hex amount)`
- `prism_darken(hex amount)`
- `prism_luminance(hex)`
- `prism_contrast(first second)`
- `prism_palette(base count)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `probability_basic` — probability — **beta**

probability_basic 0.2.0 — probability

Functions:
- `probability_basic_factorial(n)`
- `probability_basic_permutations(n r)`
- `probability_basic_combinations(n r)`
- `probability_basic_binomial(n k p)`
- `probability_basic_mean(xs)`
- `probability_basic_variance(xs)`
- `probability_basic_uniform(a b)`
- `probability_basic_normal_pdf(x mean sd)`
- `probability_basic_bayes(p_a p_b_given_a p_b)`
- `probability_basic_odds(p)`
- `probability_basic_expected(values probabilities)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `probability_dist` — probability — **beta**

probability_dist 0.2.0 — probability

Functions:
- `probability_dist_factorial(n)`
- `probability_dist_permutations(n r)`
- `probability_dist_combinations(n r)`
- `probability_dist_binomial(n k p)`
- `probability_dist_mean(xs)`
- `probability_dist_variance(xs)`
- `probability_dist_uniform(a b)`
- `probability_dist_normal_pdf(x mean sd)`
- `probability_dist_bayes(p_a p_b_given_a p_b)`
- `probability_dist_odds(p)`
- `probability_dist_erf(x)`
- `probability_dist_normal_cdf(x mean sd)`
- `probability_dist_binomial_pmf(n k p)`
- `probability_dist_binomial_cdf(n k p)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `probability_odds` — probability — **beta**

probability_odds 0.2.0 — probability

Functions:
- `probability_odds_factorial(n)`
- `probability_odds_permutations(n r)`
- `probability_odds_combinations(n r)`
- `probability_odds_binomial(n k p)`
- `probability_odds_mean(xs)`
- `probability_odds_variance(xs)`
- `probability_odds_uniform(a b)`
- `probability_odds_normal_pdf(x mean sd)`
- `probability_odds_bayes(p_a p_b_given_a p_b)`
- `probability_odds_odds(p)`
- `probability_odds_from_odds(o)`
- `probability_odds_log_odds(p)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `probability_sampling` — probability — **beta**

probability_sampling 0.2.0 — probability

Functions:
- `probability_sampling_factorial(n)`
- `probability_sampling_permutations(n r)`
- `probability_sampling_combinations(n r)`
- `probability_sampling_binomial(n k p)`
- `probability_sampling_mean(xs)`
- `probability_sampling_variance(xs)`
- `probability_sampling_uniform(a b)`
- `probability_sampling_normal_pdf(x mean sd)`
- `probability_sampling_bayes(p_a p_b_given_a p_b)`
- `probability_sampling_odds(p)`
- `probability_sampling_shuffle(xs)`
- `probability_sampling_sample(xs n)`
- `probability_sampling_weighted_choice(values weights)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `prompt` — agent — **stable**

prompt 0.1.0 — agent

Functions:
- `prompt_render(template variables)`
- `prompt_message(role content)`
- `prompt_messages(system user)`
- `prompt_assistant(messages content)`
- `prompt_estimate_tokens(text)`
- `prompt_levenshtein(left right)`
- `prompt_eval_exact(output expected)`
- `prompt_eval_contains(output expected)`
- `prompt_eval_similarity(output expected)`
- `prompt_eval(output expected threshold)`
- `prompt_dataset(examples)`
- `prompt_few_shot(system examples question)`
- `prompt_json_schema(fields)`
- `prompt_parse_json(text)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `quantum` — scientific — **beta**

quantum 0.1.0 — scientific

Functions:
- `quantum_complex(re im)`
- `quantum_zero(qubits)`
- `quantum_mul(left right)`
- `quantum_add(left right)`
- `quantum_scale(value factor)`
- `quantum_bit(index bit)`
- `quantum_single(state qubit matrix)`
- `quantum_x(state qubit)`
- `quantum_y(state qubit)`
- `quantum_z(state qubit)`
- `quantum_h(state qubit)`
- `quantum_rx(state qubit angle)`
- `quantum_ry(state qubit angle)`
- `quantum_rz(state qubit angle)`
- `quantum_cnot(state control target)`
- `quantum_run(qubits gates)`
- `quantum_probabilities(state)`
- `quantum_measure(state)`
- `quantum_bitstring(index qubits)`
- `quantum_histogram(state shots)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `rag` — agent — **stable**

rag 0.1.0 — agent

Functions:
- `rag_chunk(text size overlap)`
- `rag_terms(text)`
- `rag_index(documents)`
- `rag_document_frequency(chunks)`
- `rag_score(index chunk query_terms)`
- `rag_compare(left right)`
- `rag_retrieve(index query k)`
- `rag_context(results)`
- `rag_prompt(query results)`
- `rag_citations(results)`
- `rag_evaluate(results expected)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `reagent` — scientific — **experimental**

reagent 0.1.0 — scientific

Functions:
- `reagent_mass(symbol)`
- `reagent_molar_mass(formula)`
- `reagent_ph(concentration)`
- `reagent_poh(concentration)`
- `reagent_dilution(initial_concentration initial_volume final_volume)`
- `reagent_moles(mass molar_mass)`
- `reagent_molarity(moles volume_liters)`
- `reagent_percent_yield(actual theoretical)`
- `reagent_ideal_gas(pressure volume temperature)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `redis` — data — **stable**

redis 0.1.0 — data

Functions:
- `redis_utf8_len(text)`
- `redis_parse_int(text)`
- `redis_take_bytes(text count)`
- `redis_resp_encode(parts)`
- `redis_parse(text)`
- `redis_command(socket parts)`
- `redis_call(host port parts)`
- `redis_ping(host port)`
- `redis_get(host port key)`
- `redis_set(host port key value)`
- `redis_setex(host port key seconds value)`
- `redis_del(host port keys)`
- `redis_incr(host port key)`
- `redis_expire(host port key seconds)`
- `redis_publish(host port channel message)`
- `redis_push(host port queue value)`
- `redis_pop(host port queue)`
- `redis_lrange(host port queue start stop)`
- `redis_hset(host port key field value)`
- `redis_hget(host port key field)`
- `redis_hgetall(host port key)`
- `redis_auth(host port password)`
- `redis_select(host port index)`
- `redis_pipeline(host port commands)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `robot_kinematics` — robot — **experimental**

robot_kinematics 0.1.0 — robot

Functions:
- `robot_kinematics_clamp_speed(speed max_speed)`
- `robot_kinematics_wheel_turns(distance radius)`
- `robot_kinematics_ticks_to_distance(ticks per_rev radius)`
- `robot_kinematics_distance_to_ticks(distance per_rev radius)`
- `robot_kinematics_pid(error previous integral kp ki kd)`
- `robot_kinematics_angle_wrap(angle)`
- `robot_kinematics_deg_to_rad(d)`
- `robot_kinematics_rad_to_deg(r)`
- `robot_kinematics_sensor_map(value in_min in_max out_min out_max)`
- `robot_kinematics_smooth(previous current alpha)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `robotics` — package — **experimental**

robotics 0.1.0 — small kinematics helpers.

Functions:
- `clamp_speed(speed max_speed)`
- `wheel_turns(distance wheel_radius)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `scrape` — web — **stable**

scrape 0.1.0 — web

Functions:
- `scrape_host(url)`
- `scrape_allowed_url(url)`
- `scrape_fetch(url headers)`
- `scrape_select(html selector)`
- `scrape_text(html selector)`
- `scrape_attr(html selector attribute)`
- `scrape_origin(url)`
- `scrape_normalize_path(path)`
- `scrape_resolve(base href)`
- `scrape_links(base html)`
- `scrape_images(base html)`
- `scrape_tables(html)`
- `scrape_meta(html)`
- `scrape_title(html)`
- `scrape_forms(base html)`
- `scrape_extract(html selectors)`
- `scrape_crawl(start max_depth limit)`
- `scrape_json_ld(html)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `security` — security — **stable**

security 0.1.0 — security

Functions:
- `security_caesar(text shift)`
- `security_rot13(text)`
- `security_xor_bytes(text key)`
- `security_hex_bytes(bytes)`
- `security_unhex_bytes(text)`
- `security_xor_hex(text key)`
- `security_xor_decode_hex(encoded key)`
- `security_entropy(text)`
- `security_password_strength(password)`
- `security_is_hex(text)`
- `security_is_base64(text)`
- `security_decode_auto(text)`
- `security_find_flags(text)`
- `security_constant_time_eq(left right)`
- `security_fingerprint(text)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `serialization` — data — **stable**

serialization 0.1.0 — data

Functions:
- `serialization_indent(line)`
- `serialization_strip_comment(line)`
- `serialization_next_line(lines index)`
- `serialization_scalar(text)`
- `serialization_is_pair(text)`
- `serialization_parse_block(lines index indent)`
- `serialization_yaml_parse(text)`
- `serialization_yaml_scalar(value indent)`
- `serialization_yaml_dump(value)`
- `serialization_yaml_indent(value spaces)`
- `serialization_utf8(text)`
- `serialization_from_utf8(bytes)`
- `serialization_hex_encode(bytes)`
- `serialization_hex_decode(text)`
- `serialization_u16(value)`
- `serialization_u32(value)`
- `serialization_u64(value)`
- `serialization_float_bytes(value)`
- `serialization_msgpack_encode(value)`
- `serialization_msgpack_hex(value)`
- `serialization_mp_need(cursor count)`
- `serialization_mp_uint(cursor count)`
- `serialization_mp_read(cursor)`
- `serialization_msgpack_decode(text)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `sse` — web — **experimental**

sse 0.1.0 — web

Functions:
- `sse_parse(text)`
- `sse_format(event data id retry)`
- `sse_fetch(url headers)`
- `sse_last_event_id(events)`
- `sse_data_events(events)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `statistics` — scientific — **stable**

statistics 0.1.0 — scientific

Functions:
- `statistics_is_nan(value)`
- `statistics_require_finite(values)`
- `statistics_sum(values)`
- `statistics_mean(values)`
- `statistics_median(values)`
- `statistics_mode(values)`
- `statistics_variance(values)`
- `statistics_stddev(values)`
- `statistics_percentile(values percent)`
- `statistics_zscore(value mean stddev)`
- `statistics_correlation(left right)`
- `statistics_linear_regression(xs ys)`
- `statistics_normal_pdf(x mean stddev)`
- `statistics_erf(x)`
- `statistics_normal_cdf(x mean stddev)`
- `statistics_histogram(values bins)`
- `statistics_summary(values)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `stats_basic` — stats — **beta**

stats_basic 0.1.0 — stats

Functions:
- `stats_basic_sum(xs)`
- `stats_basic_mean(xs)`
- `stats_basic_median(xs)`
- `stats_basic_variance(xs)`
- `stats_basic_stddev(xs)`
- `stats_basic_minimum(xs)`
- `stats_basic_maximum(xs)`
- `stats_basic_range(xs)`
- `stats_basic_normalize(xs)`
- `stats_basic_zscore(xs x)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `stats_correlation` — stats — **beta**

stats_correlation 0.2.0 — stats

Functions:
- `stats_correlation_sum(xs)`
- `stats_correlation_mean(xs)`
- `stats_correlation_median(xs)`
- `stats_correlation_variance(xs)`
- `stats_correlation_stddev(xs)`
- `stats_correlation_minimum(xs)`
- `stats_correlation_maximum(xs)`
- `stats_correlation_range(xs)`
- `stats_correlation_normalize(xs)`
- `stats_correlation_zscore(xs x)`
- `stats_correlation_covariance(xs ys)`
- `stats_correlation_pearson(xs ys)`
- `stats_correlation_ranks(xs)`
- `stats_correlation_spearman(xs ys)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `stats_moving` — stats — **beta**

stats_moving 0.2.0 — stats

Functions:
- `stats_moving_sum(xs)`
- `stats_moving_mean(xs)`
- `stats_moving_median(xs)`
- `stats_moving_variance(xs)`
- `stats_moving_stddev(xs)`
- `stats_moving_minimum(xs)`
- `stats_moving_maximum(xs)`
- `stats_moving_range(xs)`
- `stats_moving_normalize(xs)`
- `stats_moving_zscore(xs x)`
- `stats_moving_sma(xs window)`
- `stats_moving_ema(xs alpha)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `stats_outlier` — stats — **beta**

stats_outlier 0.2.0 — stats

Functions:
- `stats_outlier_sum(xs)`
- `stats_outlier_mean(xs)`
- `stats_outlier_median(xs)`
- `stats_outlier_variance(xs)`
- `stats_outlier_stddev(xs)`
- `stats_outlier_minimum(xs)`
- `stats_outlier_maximum(xs)`
- `stats_outlier_range(xs)`
- `stats_outlier_normalize(xs)`
- `stats_outlier_zscore(xs x)`
- `stats_outlier_quartiles(xs)`
- `stats_outlier_iqr_bounds(xs)`
- `stats_outlier_outliers(xs)`
- `stats_outlier_zscore_outliers(xs threshold)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `svgchart` — visualization — **stable**

svgchart 0.1.0 — visualization

Functions:
- `svg_escape(text)`
- `svg_value(item)`
- `svg_header(width height title)`
- `svg_max(values)`
- `svg_bar(values width height title)`
- `svg_line(values width height title)`
- `svg_scatter(points width height title)`
- `svg_pie(values width height title)`
- `svg_sparkline(values width height)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `system_path` — system — **experimental**

system_path 0.1.0 — system

Functions:
- `system_path_path_join(a b)`
- `system_path_path_split(p)`
- `system_path_ext(p)`
- `system_path_basename(p)`
- `system_path_dirname(p)`
- `system_path_normalize_path(p)`
- `system_path_is_abs(p)`
- `system_path_strip_ext(p)`
- `system_path_add_ext(p e)`
- `system_path_quote(s)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `tally` — finance — **stable**

tally 0.1.0 — finance

Functions:
- `tally_symbol(currency)`
- `tally_zero(currency)`
- `tally_from_minor(minor currency)`
- `tally_parse(text currency)`
- `tally_add(first second)`
- `tally_subtract(first second)`
- `tally_multiply(money factor)`
- `tally_allocate(money ratios)`
- `tally_group(value locale)`
- `tally_format(money locale)`
- `tally_convert(money rate target)`
- `tally_is_negative(money)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `tandem` — data — **beta**

tandem 0.1.0 — data

Functions:
- `tandem_new()`
- `tandem_push(queue value)`
- `tandem_pop(queue)`
- `tandem_peek(queue)`
- `tandem_rotate(queue)`
- `tandem_stack_new()`
- `tandem_stack_push(stack value)`
- `tandem_stack_pop(stack)`
- `tandem_priority_push(queue value priority)`
- `tandem_priority_pop(queue)`
- `tandem_ring(buffer value capacity)`
- `tandem_batch(queue size)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `tasks` — data — **beta**

tasks 0.1.0 — data

Functions:
- `tasks_app(name retries)`
- `tasks_register(app name handler)`
- `tasks_next_id(app)`
- `tasks_delay(app name args kwargs)`
- `tasks_apply_async(app name args kwargs countdown_ms)`
- `tasks_run_due(app)`
- `tasks_dequeue(app)`
- `tasks_ack(app message result)`
- `tasks_nack(app message error)`
- `tasks_execute(app message)`
- `tasks_worker(app limit)`
- `tasks_result(app task_id)`
- `tasks_wait(app task_id timeout_ms)`
- `tasks_chain(app task_names)`
- `tasks_group(app task_names)`
- `tasks_chord(app task_names callback)`
- `tasks_retry_later(app message delay_ms)`
- `tasks_requeue_dead(app)`
- `tasks_stats(app)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `testing` — tooling — **stable**

testing 0.1.0 — tooling

Functions:
- `testing_suite(name)`
- `testing_case(suite name handler)`
- `testing_assert(condition message)`
- `testing_assert_eq(actual expected)`
- `testing_assert_close(actual expected tolerance)`
- `testing_assert_contains(text part)`
- `testing_expect_error(handler)`
- `testing_run(suite)`
- `testing_report(results)`
- `testing_property(cases handler)`
- `testing_random_list(count low high)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `testkit` — package — **experimental**

testkit 0.1.0 — fluent assertion helpers.

Functions:
- `assert_ok(value)`
- `assert_between(value low high)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `text_basic` — text — **experimental**

text_basic 0.1.0 — text

Functions:
- `text_basic_upper(s)`
- `text_basic_lower(s)`
- `text_basic_trim(s)`
- `text_basic_starts_with(s p)`
- `text_basic_ends_with(s p)`
- `text_basic_split_words(s)`
- `text_basic_join_words(xs)`
- `text_basic_repeat(s n)`
- `text_basic_reverse(s)`
- `text_basic_count(s sub)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `time_basic` — time — **experimental**

time_basic 0.1.0 — time

Functions:
- `time_basic_seconds(n)`
- `time_basic_minutes(n)`
- `time_basic_hours(n)`
- `time_basic_days(n)`
- `time_basic_to_ms(n)`
- `time_basic_to_s(n)`
- `time_basic_clamp_duration(n low high)`
- `time_basic_is_leap(y)`
- `time_basic_days_in_month(y m)`
- `time_basic_format_clock(total)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `tracing` — observability — **beta**

tracing 0.1.0 — observability

Functions:
- `tracing_span(name)`
- `tracing_span_with(name attrs)`
- `tracing_child(parent name)`
- `tracing_end(span)`
- `tracing_timer_start(label)`
- `tracing_timer_stop(timer)`
- `tracing_secret_key(key)`
- `tracing_redact(value)`
- `tracing_event(level message fields)`
- `tracing_log(level message)`
- `tracing_json_lines(events)`
- `tracing_span_event(span name fields)`
- `tracing_sample(rate)`
- `tracing_histogram(values buckets)`
- `tracing_percentile(values percent)`
- `tracing_otlp_attribute(key value)`
- `tracing_otlp_attributes(fields)`
- `tracing_export_otlp(spans service)`
- `tracing_summary(events)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `tui` — tooling — **beta**

tui 0.1.0 — tooling

Functions:
- `tui_style(text fg bg bold underline)`
- `tui_color(text fg)`
- `tui_bold(text)`
- `tui_clear()`
- `tui_move(row col)`
- `tui_hide_cursor()`
- `tui_show_cursor()`
- `tui_repeat(text count)`
- `tui_pad(text width)`
- `tui_box(title lines width)`
- `tui_table(headers rows widths)`
- `tui_progress(percent width)`
- `tui_spinner(frame)`
- `tui_bar(value maximum width)`
- `tui_rainbow(text)`
- `tui_cmatrix_frame(width height charset)`
- `tui_center(text width)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `ui` — graphics — **experimental**

ui 0.1.0 — graphics

Functions:
- `ui_inside(x y w h mx my)`
- `ui_panel(x y w h)`
- `ui_label(text x y size r g b a)`
- `ui_button(x y w h label mx my pressed)`
- `ui_slider(x y w value minimum maximum mx my pressed)`
- `ui_checkbox(x y checked mx my pressed)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `validate_core` — validate — **experimental**

validate_core 0.1.0 — validate

Functions:
- `validate_core_is_empty(x)`
- `validate_core_is_number(x)`
- `validate_core_is_string(x)`
- `validate_core_is_list(x)`
- `validate_core_is_dict(x)`
- `validate_core_is_bool(x)`
- `validate_core_between(x low high)`
- `validate_core_positive(x)`
- `validate_core_negative(x)`
- `validate_core_non_empty(x)`

Limits: experimental; no compatibility guarantee. Inputs are validated only where documented in the source.

## `vector` — agent — **stable**

vector 0.1.0 — agent

Functions:
- `vector_hash_word(word dim)`
- `vector_embed(text dim)`
- `vector_cosine(left right)`
- `vector_store(dim)`
- `vector_upsert(store id text metadata)`
- `vector_delete(store id)`
- `vector_compare_score(left right)`
- `vector_search(store query k)`
- `vector_chunk(text size overlap)`
- `vector_index_chunks(store chunks metadata)`
- `vector_dump(store)`
- `vector_load(text dim)`
- `vector_size(store)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `verdict` — automation — **beta**

verdict 0.1.0 — automation

Functions:
- `verdict_new(name)`
- `verdict_add(engine id predicate action)`
- `verdict_matches(engine context)`
- `verdict_evaluate(engine context)`
- `verdict_first(engine context)`
- `verdict_remove(engine id)`
- `verdict_count(engine)`
- `verdict_explain(engine context)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `web_url` — web — **stable**

web_url 0.1.0 — web

Functions:
- `web_url_strip_fragment(value)`
- `web_url_origin(value)`
- `web_url_normalize_path(path)`
- `web_url_url_join(base path)`
- `web_url_encode_component(value)`
- `web_url_url_params(base pairs)`
- `web_url_query_get(query key)`
- `web_url_status_ok(code)`
- `web_url_status_error(code)`
- `web_url_method_get(verb)`
- `web_url_method_post(verb)`
- `web_url_header_get(headers name)`
- `web_url_header_set(headers name value)`
- `web_url_cookie_parse(text)`

Limits: audited; invalid inputs raise a descriptive error, and regression cases live in `packages/behavior.tsv` and `packages/behavior_errors.tsv`.

## `webapp` — web — **beta**

webapp 0.1.0 — web

Functions:
- `webapp_new()`
- `webapp_route(app verb path handler)`
- `webapp_get(app path handler)`
- `webapp_post(app path handler)`
- `webapp_put(app path handler)`
- `webapp_delete(app path handler)`
- `webapp_use(app middleware)`
- `webapp_split(path)`
- `webapp_match_route(route verb path)`
- `webapp_find(app verb path)`
- `webapp_response(status body headers)`
- `webapp_json(value status)`
- `webapp_html(body status)`
- `webapp_redirect(location status)`
- `webapp_not_found()`
- `webapp_dispatch(app request)`
- `webapp_cookie(name value max_age path)`
- `webapp_parse_cookies(headers)`
- `webapp_query_string(query)`
- `webapp_static(root request)`
- `webapp_handle(request)`
- `webapp_serve(bind app max_requests)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.

## `workflow` — automation — **beta**

workflow 0.1.0 — automation

Functions:
- `workflow_new(name)`
- `workflow_node(workflow name handler)`
- `workflow_retry(workflow name attempts)`
- `workflow_edge(workflow source target)`
- `workflow_indegree(workflow)`
- `workflow_order(workflow)`
- `workflow_validate(workflow)`
- `workflow_run(workflow context)`
- `workflow_dot(workflow)`
- `workflow_pipeline(handlers)`

Limits: beta. Package-level happy-path cases are in `packages/behavior.tsv`; every exported function has an arity invalid-input case in `packages/behavior_errors.tsv`. Domain-specific invalid inputs are tracked in `packages/STATUS.tsv`. Not a hot path unless noted in the source.
