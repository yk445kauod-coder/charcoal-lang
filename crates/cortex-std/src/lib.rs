#![forbid(unsafe_code)]

use cortex_vm::{DecimalValue, DictValue, NativeFn, Object, RuntimeError, Value, Vm};

#[cfg(feature = "ai")]
mod ai;
mod canvas;
mod cli;
mod collections;
mod crypto;
mod csv;
mod encoding;
mod html;
mod http;
mod io;
mod math;
mod net;
mod nn;
mod serial;
mod template;
mod tensor;
mod text;
mod time;
mod training;
mod web;

pub struct Stdlib;

static NATIVES: &[(&str, u8, NativeFn)] = &[
    ("_conditional", 3, native_conditional),
    ("color_hex", 1, canvas::color_hex),
    ("recursion_limit", 1, native_recursion_limit),
    ("len", 1, native_len),
    ("pending", 0, native_pending),
    ("cancel", 1, native_cancel),
    ("str", 1, native_str),
    ("int", 1, native_int),
    ("float", 1, native_float),
    ("decimal", 1, native_decimal),
    ("decimal_from_parts", 2, native_decimal_from_parts),
    ("bool", 1, native_bool),
    ("type", 1, native_type),
    ("error_code", 1, native_error_code),
    ("error_message", 1, native_error_message),
    ("error_kind", 1, native_error_kind),
    ("error_data", 1, native_error_data),
    ("error_cause", 1, native_error_cause),
    ("_raise_from", 2, native_raise_from),
    ("abs", 1, native_abs),
    ("min", 2, native_min),
    ("max", 2, native_max),
    ("print", 1, native_print),
    ("flush", 0, io::flush),
    ("read_line", 0, io::read_line),
    ("read_file", 1, io::read_file),
    ("read_bytes", 1, io::read_bytes),
    ("write_file", 2, io::write_file),
    ("write_bytes", 2, io::write_bytes),
    ("atomic_write", 2, io::atomic_write),
    ("atomic_write_bytes", 2, io::atomic_write_bytes),
    ("append_file", 2, io::append_file),
    ("save_floats", 2, io::save_floats),
    ("load_floats", 1, io::load_floats),
    ("save_state", 2, io::save_state),
    ("load_state", 1, io::load_state),
    ("file_exists", 1, io::file_exists),
    ("make_dir", 1, io::make_dir),
    ("mkdir", 1, io::make_dir),
    ("make_dir_all", 1, io::make_dir_all),
    ("mkdir_all", 1, io::make_dir_all),
    ("remove_file", 1, io::remove_file),
    ("delete_file", 1, io::remove_file),
    ("rm", 1, io::remove_file),
    ("rename", 2, io::rename),
    ("move", 2, io::rename),
    ("copy_file", 2, io::copy_file),
    ("path_join", 2, io::path_join),
    ("path_dirname", 1, io::path_dirname),
    ("path_basename", 1, io::path_basename),
    ("path_ext", 1, io::path_ext),
    ("read_dir", 1, io::read_dir),
    ("stat", 1, io::stat),
    ("argv0", 0, io::argv0),
    ("process_name", 0, io::process_name),
    ("log_debug", 1, io::log_debug),
    ("log_info", 1, io::log_info),
    ("log_warn", 1, io::log_warn),
    ("log_error", 1, io::log_error),
    ("log_set_level", 1, io::log_set_level),
    ("log_to_file", 1, io::log_to_file),
    ("cwd", 0, io::cwd),
    ("chdir", 1, io::chdir),
    ("run_process", 2, io::run_process),
    ("env", 1, io::env),
    ("args", 0, io::args),
    ("parse_args", 2, cli::parse_args),
    ("sleep", 1, io::sleep),
    ("terminal_width", 0, io::terminal_width),
    ("terminal_height", 0, io::terminal_height),
    ("terminal_size", 0, io::terminal_size),
    ("is_tty", 0, io::is_tty),
    ("raw_mode", 1, io::raw_mode),
    ("web_render", 1, web::render),
    ("web_title", 1, web::title),
    ("web_css", 1, web::css),
    ("web_route", 0, web::route),
    ("web_storage_get", 1, web::storage_get),
    ("web_storage_set", 2, web::storage_set),
    ("matches", 2, native_matches),
    ("find", 2, native_find),
    ("replace", 3, native_replace),
    ("replace_literal", 3, native_replace_literal),
    ("repeat", 2, text::repeat),
    ("display_width", 1, text::display_width),
    ("grapheme_count", 1, text::grapheme_count),
    ("push", 2, collections::push),
    ("pop", 1, collections::pop),
    ("remove_at", 2, collections::remove_at),
    ("first", 1, collections::first),
    ("last", 1, collections::last),
    ("concat", 2, collections::concat),
    ("slice", 3, collections::slice),
    ("reverse", 1, collections::reverse),
    ("sort", 1, collections::sort),
    ("sort_by", 2, collections::sort_by),
    ("sort_key", 2, collections::sort_key),
    ("map", 2, collections::map),
    ("filter", 2, collections::filter),
    ("shuffle", 1, collections::shuffle),
    ("shuffle_seed", 2, collections::shuffle_seed),
    ("top_k", 3, collections::top_k),
    ("top_k_key", 3, collections::top_k_key),
    ("copy", 1, collections::copy),
    ("deepcopy", 1, collections::deepcopy),
    ("contains", 2, collections::contains),
    ("index_of", 2, collections::index_of),
    ("join", 2, collections::join),
    ("split", 2, collections::split),
    ("chars", 1, collections::chars),
    ("keys", 1, collections::keys),
    ("values", 1, collections::values),
    ("items", 1, collections::items),
    ("has_key", 2, collections::has_key),
    ("remove_key", 2, collections::remove_key),
    ("without_key", 2, collections::without_key),
    ("batch", 2, collections::batch),
    ("split_dataset", 2, collections::split_dataset),
    ("count_by", 2, collections::count_by),
    ("group_by", 2, collections::group_by),
    ("chain", 1, collections::chain),
    ("product", 2, collections::product),
    ("combinations", 2, collections::combinations),
    ("zip_longest", 3, collections::zip_longest),
    ("get", 3, collections::get),
    ("unique", 1, collections::unique),
    ("set_union", 2, collections::set_union),
    ("set_intersect", 2, collections::set_intersect),
    ("set_diff", 2, collections::set_diff),
    ("zip", 2, collections::zip),
    ("enumerate", 1, collections::enumerate),
    ("flatten", 1, collections::flatten),
    ("take", 2, collections::take),
    ("drop", 2, collections::drop),
    ("chunk", 2, collections::chunk),
    ("range_step", 3, collections::range_step),
    ("sum_list", 1, collections::sum_list),
    ("min_list", 1, collections::min_list),
    ("max_list", 1, collections::max_list),
    ("repeat_list", 2, collections::repeat_list),
    ("upper", 1, text::upper),
    ("lower", 1, text::lower),
    ("trim", 1, text::trim),
    ("trim_start", 1, text::trim_start),
    ("trim_right", 1, text::trim_right),
    ("is_number", 1, text::is_number),
    ("to_number", 1, text::to_number),
    ("starts_with", 2, text::starts_with),
    ("ends_with", 2, text::ends_with),
    ("repeat_text", 2, text::repeat_text),
    ("text_builder_new", 0, text::text_builder_new),
    ("text_builder_push", 2, text::text_builder_push),
    ("text_builder_finish", 1, text::text_builder_finish),
    ("text_builder_len", 1, text::text_builder_len),
    ("text_builder", 0, text::text_builder_new),
    ("push_str", 2, text::text_builder_push),
    ("builder_len", 1, text::text_builder_len),
    ("builder_text", 1, text::text_builder_finish),
    ("ord", 1, text::ord),
    ("chr", 1, text::chr),
    ("capitalize", 1, text::capitalize),
    ("title", 1, text::title),
    ("is_digit", 1, text::is_digit),
    ("is_alpha", 1, text::is_alpha),
    ("is_space", 1, text::is_space),
    ("strip_prefix", 2, text::strip_prefix),
    ("strip_suffix", 2, text::strip_suffix),
    ("count_text", 2, text::count_text),
    ("reverse_text", 1, text::reverse_text),
    ("lines", 1, text::lines),
    ("words", 1, text::words),
    ("format", 2, text::format),
    ("camel", 1, text::camel),
    ("snake", 1, text::snake),
    ("kebab", 1, text::kebab),
    ("slug", 1, text::slug),
    ("char_code_at", 2, text::char_code_at),
    ("code_point_count", 1, text::code_point_count),
    ("char_at", 2, text::char_at),
    ("sqrt", 1, math::sqrt),
    ("matmul", 5, math::matmul),
    ("softmax", 3, math::softmax),
    ("cbrt", 1, math::cbrt),
    ("sin", 1, math::sin),
    ("cos", 1, math::cos),
    ("tan", 1, math::tan),
    ("sinh", 1, math::sinh),
    ("cosh", 1, math::cosh),
    ("tanh", 1, math::tanh),
    ("erf", 1, math::erf),
    ("erfc", 1, math::erfc),
    ("log1p", 1, math::log1p),
    ("expm1", 1, math::expm1),
    ("pow", 2, math::pow),
    ("asin", 1, math::asin),
    ("acos", 1, math::acos),
    ("atan", 1, math::atan),
    ("atan2", 2, math::atan2),
    ("log", 1, math::log),
    ("log10", 1, math::log10),
    ("exp", 1, math::exp),
    ("floor", 1, math::floor),
    ("ceil", 1, math::ceil),
    ("is_nan", 1, math::is_nan),
    ("is_finite", 1, math::is_finite),
    ("is_infinite", 1, math::is_infinite),
    ("to_fixed", 2, math::to_fixed),
    ("format_number", 2, math::to_fixed),
    ("v_add", 2, math::v_add),
    ("v_sub", 2, math::v_sub),
    ("v_mul", 2, math::v_mul),
    ("v_div", 2, math::v_div),
    ("v_scale", 2, math::v_scale),
    ("v_exp", 1, math::v_exp),
    ("v_tanh", 1, math::v_tanh),
    ("v_relu", 1, math::v_relu),
    ("v_sum", 1, math::v_sum),
    ("v_max", 1, math::v_max),
    ("v_min", 1, math::v_min),
    ("zeros", 1, math::zeros),
    ("filled", 2, math::filled),
    ("matmul_f64", 5, math::matmul_f64),
    ("transpose", 3, math::transpose),
    ("logsumexp", 3, math::logsumexp),
    ("log_softmax", 3, math::log_softmax),
    ("cross_entropy", 4, math::cross_entropy),
    ("mse", 2, math::mse),
    ("mae", 2, math::mae),
    ("binary_cross_entropy", 2, math::binary_cross_entropy),
    ("sgd_update", 3, math::sgd_update),
    ("sgd_momentum_update", 5, math::sgd_momentum_update),
    ("adam_update", 6, math::adam_update),
    ("lr_step", 4, math::lr_step),
    ("lr_cosine", 4, math::lr_cosine),
    ("clip_grad_norm", 2, math::clip_grad_norm),
    ("seed", 1, math::seed),
    ("normal_random", 2, math::normal_random),
    ("xavier_uniform", 2, math::xavier_uniform),
    ("kaiming_uniform", 2, math::kaiming_uniform),
    ("rand_matrix", 4, math::rand_matrix),
    ("pi", 0, math::pi),
    ("e", 0, math::e),
    ("random", 0, math::random),
    ("random_int", 2, math::random_int),
    ("hypot", 2, math::hypot),
    ("sign", 1, math::sign),
    ("gcd", 2, math::gcd),
    ("lcm", 2, math::lcm),
    ("is_prime", 1, math::is_prime),
    ("factorial", 1, math::factorial),
    ("fib", 1, math::fib),
    ("deg", 1, math::deg),
    ("rad", 1, math::rad),
    ("clamp_num", 3, math::clamp_num),
    ("lerp", 3, math::lerp),
    ("bit_xor", 2, math::bit_xor),
    ("bit_and", 2, math::bit_and),
    ("bit_or", 2, math::bit_or),
    ("bit_not", 1, math::bit_not),
    ("shift_left", 2, math::shift_left),
    ("shift_right", 2, math::shift_right),
    ("hex_encode", 1, encoding::hex_encode),
    ("hex_decode", 1, encoding::hex_decode),
    ("base64_encode", 1, encoding::base64_encode),
    ("base64_decode", 1, encoding::base64_decode),
    ("base64url_encode_hex", 1, encoding::base64url_encode_hex),
    ("base64url_decode_hex", 1, encoding::base64url_decode_hex),
    ("sha256", 1, crypto::sha256),
    ("sha512", 1, crypto::sha512),
    ("sha256_bytes", 1, crypto::sha256_bytes),
    ("sha512_bytes", 1, crypto::sha512_bytes),
    ("hmac_sha256", 2, crypto::hmac_sha256),
    ("pbkdf2_sha256", 4, crypto::pbkdf2_sha256),
    ("secure_compare", 2, crypto::secure_compare),
    ("random_bytes", 1, crypto::random_bytes),
    ("uuid", 0, crypto::uuid),
    ("url_encode", 1, encoding::url_encode),
    ("url_decode", 1, encoding::url_decode),
    ("html_escape", 1, encoding::html_escape),
    ("html_unescape", 1, encoding::html_unescape),
    ("json_escape", 1, encoding::json_escape),
    ("json_unescape", 1, encoding::json_unescape),
    ("json_parse", 1, encoding::json_parse),
    ("json_stringify", 1, encoding::json_stringify),
    ("now_ms", 0, time::now_ms),
    ("now_s", 0, time::now_s),
    ("fake_now", 1, time::fake_now),
    ("local_time", 2, time::local_time),
    ("format_time", 3, time::format_time),
    ("time_add", 2, time::time_add),
    ("time_diff", 2, time::time_diff),
    ("format_epoch", 2, time::format_epoch),
    ("canvas_new", 2, canvas::new_canvas),
    ("canvas_width", 0, canvas::width),
    ("canvas_height", 0, canvas::height),
    ("canvas_get", 2, canvas::get),
    ("canvas_text_width", 2, canvas::text_width),
    ("canvas_text_height", 2, canvas::text_height),
    ("canvas_push", 0, canvas::push),
    ("canvas_pop", 0, canvas::pop),
    ("canvas_translate", 2, canvas::translate),
    ("canvas_scale", 2, canvas::scale),
    ("canvas_rotate", 1, canvas::rotate),
    ("canvas_path_begin", 0, canvas::path_begin),
    ("canvas_move_to", 2, canvas::move_to),
    ("canvas_line_to", 2, canvas::line_to),
    ("canvas_quad_to", 4, canvas::quad_to),
    ("canvas_cubic_to", 6, canvas::cubic_to),
    ("canvas_path_close", 0, canvas::path_close),
    ("canvas_image_load", 1, canvas::image_load),
    ("canvas_image_from_base64", 1, canvas::image_from_base64),
    ("canvas_image_draw", 3, canvas::image_draw),
    ("canvas_image_draw_scaled", 5, canvas::image_draw_scaled),
    ("canvas_image_width", 1, canvas::image_width),
    ("canvas_image_height", 1, canvas::image_height),
    ("canvas_image_save", 2, canvas::image_save),
    ("canvas_save", 1, canvas::save),
    ("canvas_image_get", 3, canvas::image_get),
    ("canvas_image_resize", 3, canvas::image_resize),
    ("canvas_image_grayscale", 1, canvas::image_grayscale),
    ("canvas_image_blur", 2, canvas::image_blur),
    ("canvas_image_crop", 5, canvas::image_crop),
    ("canvas_present", 0, canvas::present),
    ("canvas_window_open", 0, canvas::window_open),
    ("canvas_key_down", 1, canvas::key_down),
    ("canvas_key_pressed", 1, canvas::key_pressed),
    ("canvas_mouse_x", 0, canvas::mouse_x),
    ("canvas_mouse_y", 0, canvas::mouse_y),
    ("canvas_mouse_down", 1, canvas::mouse_down),
    ("canvas_mouse_wheel", 0, canvas::mouse_wheel),
];

#[cfg(feature = "ai")]
static AI_NATIVES: &[(&str, u8, NativeFn)] = &[
    ("ai_load", 1, ai::load),
    ("ai_generate", 4, ai::generate),
    ("ai_forward", 2, ai::forward),
];
#[cfg(not(feature = "ai"))]
static AI_NATIVES: &[(&str, u8, NativeFn)] = &[];

static OPTIONAL_NATIVES: &[(&str, u8, u8, NativeFn)] = &[
    ("read_key", 0, 1, io::read_key),
    ("set", 0, 1, collections::set_new),
    ("add", 2, 2, collections::set_add),
    ("remove", 2, 2, collections::set_remove),
    ("union", 2, 2, collections::set_union),
    ("intersect", 2, 2, collections::set_intersect),
    ("difference", 2, 2, collections::set_diff),
    ("to_list", 1, 1, collections::set_to_list),
    ("template_render", 2, 3, template::render),
    ("template_render_file", 2, 3, template::render_file),
    ("template_render_dir", 3, 4, template::render_dir),
    ("template_context", 1, 1, template::context),
    ("range", 1, 2, native_range),
    ("range_inclusive", 2, 2, native_range_inclusive),
    ("_list_comp", 2, 3, collections::list_comprehension),
    ("_dict_comp", 3, 4, collections::dict_comprehension),
    ("parse_time", 1, 2, time::parse_time),
    ("assert", 1, 2, native_assert),
    ("assert_eq", 2, 3, native_assert_eq),
    ("sort_desc", 1, 2, collections::sort_desc),
    ("round", 1, 2, math::round),
    ("reduce", 2, 3, collections::reduce),
    ("canvas_clear", 1, 4, canvas::clear),
    ("canvas_pixel", 3, 6, canvas::pixel),
    ("canvas_line", 5, 8, canvas::line),
    ("canvas_rect", 5, 8, canvas::rect),
    ("canvas_fill_rect", 5, 8, canvas::fill_rect),
    ("canvas_circle", 4, 7, canvas::circle),
    ("canvas_fill_circle", 4, 7, canvas::fill_circle),
    ("canvas_ellipse", 5, 8, canvas::ellipse),
    ("canvas_round_rect", 6, 9, canvas::round_rect),
    ("canvas_polygon", 2, 5, canvas::polygon),
    ("canvas_text", 5, 8, canvas::text),
    ("canvas_fill", 1, 4, canvas::fill),
    ("canvas_stroke", 2, 5, canvas::stroke),
    ("canvas_image_set", 4, 7, canvas::image_set),
    ("html_select", 2, 2, html::select),
    ("html_select_text", 2, 2, html::select_text),
    ("html_select_attr", 3, 3, html::select_attr),
    ("html_text", 1, 1, html::text),
    ("http_listen", 2, 4, http::listen),
    ("http_get", 1, 1, http::get),
    ("http_post", 2, 3, http::post),
    ("http_request", 2, 4, http::request),
    ("tcp_connect", 2, 2, net::connect),
    ("tcp_send", 2, 2, net::send),
    ("tcp_recv", 1, 2, net::recv),
    ("tcp_close", 1, 1, net::close),
    ("serialize", 1, 1, serial::serialize),
    ("deserialize", 1, 1, serial::deserialize),
    ("csv_parse", 1, 2, csv::parse),
    ("csv_stringify", 1, 2, csv::stringify),
    ("sort_locale", 2, 3, collections::sort_locale),
    ("pad_left", 2, 3, text::pad_left),
    ("pad_right", 2, 3, text::pad_right),
    ("exit", 0, 1, io::exit),
    ("at_exit", 1, 1, io::at_exit),
    ("web_fetch", 2, 3, web::fetch),
    ("web_post", 3, 4, web::post),
    ("web_request", 6, 7, web::request),
    ("layer_norm", 5, 6, math::layer_norm),
    ("rms_norm", 4, 5, math::rms_norm),
    ("tensor", 1, 4, tensor::tensor),
    ("tensor_shape", 1, 1, tensor::shape),
    ("tensor_ndim", 1, 1, tensor::ndim),
    ("tensor_dtype", 1, 1, tensor::dtype),
    ("tensor_to_list", 1, 1, tensor::to_list_native),
    ("tensor_reshape", 2, 2, tensor::reshape),
    ("tensor_transpose", 1, 2, tensor::transpose),
    ("tensor_matmul", 2, 2, tensor::matmul),
    ("tensor_relu", 1, 1, tensor::relu),
    ("tensor_sigmoid", 1, 1, tensor::sigmoid),
    ("tensor_tanh", 1, 1, tensor::tanh),
    ("tensor_gelu", 1, 1, tensor::gelu),
    ("tensor_silu", 1, 1, tensor::silu),
    ("tensor_max_pool2d", 1, 4, tensor::max_pool2d),
    ("tensor_avg_pool2d", 1, 4, tensor::avg_pool2d),
    ("tensor_dropout", 2, 3, tensor::dropout),
    ("tensor_masked_fill", 3, 3, tensor::masked_fill),
    ("tensor_one_hot", 2, 2, tensor::one_hot),
    (
        "tensor_attention",
        3,
        5,
        tensor::scaled_dot_product_attention,
    ),
    ("tensor_sum", 1, 2, tensor::sum),
    ("tensor_astype", 2, 2, tensor::astype),
    ("tensor_get", 2, 2, tensor::get),
    ("tensor_requires_grad", 1, 1, tensor::requires_grad),
    ("tensor_detach", 1, 1, tensor::detach),
    ("tensor_grad", 2, 2, tensor::grad),
    ("tensor_conv2d", 2, 5, tensor::conv2d),
    ("nn_linear", 2, 4, nn::linear),
    ("nn_relu", 0, 0, nn::relu),
    ("nn_sequential", 1, 1, nn::sequential),
    ("nn_layer_norm", 1, 2, nn::layer_norm),
    ("nn_embedding", 2, 3, nn::embedding),
    ("nn_conv2d", 3, 6, nn::conv2d),
    ("nn_attention", 1, 2, nn::attention),
    ("nn_forward", 2, 2, nn::forward),
    ("nn_parameters", 1, 1, nn::parameters),
    ("nn_named_parameters", 1, 1, nn::named_parameters),
    ("nn_apply_grad", 3, 4, nn::apply_grad),
    ("nn_apply_adamw", 5, 9, nn::apply_adamw),
    ("nn_apply_momentum", 5, 5, nn::apply_momentum),
    ("nn_parameters_to_lists", 1, 1, nn::parameters_to_lists),
    ("nn_parameters_from_lists", 2, 2, nn::parameters_from_lists),
    ("nn_optimizer_to_lists", 1, 1, nn::optimizer_to_lists),
    ("nn_optimizer_from_lists", 1, 1, nn::optimizer_from_lists),
    ("nn_optimizer", 2, 7, nn::optimizer),
    ("nn_optimizer_step", 3, 3, nn::optimizer_step),
    ("nn_optimizer_state_dict", 1, 1, nn::optimizer_state_dict),
    (
        "nn_optimizer_load_state_dict",
        2,
        2,
        nn::optimizer_load_state_dict,
    ),
    ("nn_train", 1, 1, nn::train),
    ("nn_eval", 1, 1, nn::eval),
    ("no_grad", 1, 1, training::no_grad),
    ("grad_enabled", 0, 0, training::grad_enabled),
    ("lr_warmup_cosine", 4, 4, training::warmup_cosine),
    ("loss_scale", 2, 2, training::loss_scale),
    ("loss_unscale", 2, 2, training::loss_unscale),
    (
        "tensor_clip_grad_norm",
        2,
        2,
        training::clip_tensor_grad_norm,
    ),
    (
        "tensor_clip_grad_value",
        2,
        2,
        training::clip_tensor_grad_value,
    ),
];

const NATIVE_PARAMS: &[(&str, &[&str])] = &[
    ("canvas_new", &["width", "height"]),
    ("canvas_clear", &["color"]),
    ("canvas_pixel", &["x", "y", "color"]),
    ("canvas_get", &["x", "y"]),
    ("canvas_line", &["x1", "y1", "x2", "y2", "color"]),
    ("canvas_rect", &["x", "y", "w", "h", "color"]),
    ("canvas_fill_rect", &["x", "y", "w", "h", "color"]),
    ("canvas_circle", &["cx", "cy", "r", "color"]),
    ("canvas_fill_circle", &["cx", "cy", "r", "color"]),
    ("canvas_ellipse", &["cx", "cy", "rx", "ry", "color"]),
    ("canvas_round_rect", &["x", "y", "w", "h", "r", "color"]),
    ("canvas_polygon", &["points", "color"]),
    ("canvas_text", &["text", "x", "y", "size", "color"]),
    ("canvas_text_width", &["text", "size"]),
    ("canvas_text_height", &["text", "size"]),
    ("canvas_fill", &["color"]),
    ("canvas_stroke", &["width", "color"]),
    ("canvas_translate", &["x", "y"]),
    ("canvas_scale", &["x", "y"]),
    ("canvas_rotate", &["angle"]),
    ("canvas_move_to", &["x", "y"]),
    ("canvas_line_to", &["x", "y"]),
    ("canvas_quad_to", &["x1", "y1", "x2", "y2"]),
    ("canvas_cubic_to", &["x1", "y1", "x2", "y2", "x3", "y3"]),
    ("canvas_image_load", &["path"]),
    ("canvas_image_from_base64", &["data"]),
    ("canvas_image_draw", &["id", "x", "y"]),
    ("canvas_image_draw_scaled", &["id", "x", "y", "w", "h"]),
    ("canvas_image_width", &["id"]),
    ("canvas_image_height", &["id"]),
    ("canvas_image_save", &["id", "path"]),
    ("canvas_image_get", &["id", "x", "y"]),
    ("canvas_image_set", &["id", "x", "y", "color"]),
    ("canvas_image_resize", &["id", "w", "h"]),
    ("canvas_image_grayscale", &["id"]),
    ("canvas_image_blur", &["id", "sigma"]),
    ("canvas_image_crop", &["id", "x", "y", "w", "h"]),
    ("canvas_key_down", &["key"]),
    ("canvas_key_pressed", &["key"]),
    ("canvas_mouse_down", &["button"]),
    ("canvas_save", &["path"]),
    ("http_get", &["url"]),
    ("http_post", &["url", "body", "content_type"]),
    ("http_request", &["method", "url", "headers", "body"]),
    (
        "http_listen",
        &["bind", "handler", "on_error", "max_requests"],
    ),
    ("tcp_connect", &["host", "port"]),
    ("tcp_send", &["socket", "text"]),
    ("tcp_recv", &["socket", "max_bytes"]),
    ("tcp_close", &["socket"]),
    ("tensor", &["value", "shape", "dtype", "requires_grad"]),
    ("tensor_shape", &["value"]),
    ("tensor_ndim", &["value"]),
    ("tensor_dtype", &["value"]),
    ("tensor_to_list", &["value"]),
    ("tensor_reshape", &["value", "shape"]),
    ("tensor_transpose", &["value", "axes"]),
    ("tensor_matmul", &["left", "right"]),
    ("tensor_relu", &["value"]),
    ("tensor_sigmoid", &["value"]),
    ("tensor_tanh", &["value"]),
    ("tensor_gelu", &["value"]),
    ("tensor_silu", &["value"]),
    (
        "tensor_max_pool2d",
        &["value", "kernel", "stride", "padding"],
    ),
    (
        "tensor_avg_pool2d",
        &["value", "kernel", "stride", "padding"],
    ),
    ("tensor_dropout", &["value", "probability", "training"]),
    ("tensor_masked_fill", &["value", "mask", "fill"]),
    ("tensor_one_hot", &["indices", "classes"]),
    ("tensor_attention", &["q", "k", "v", "mask", "causal"]),
    ("tensor_sum", &["value", "axis"]),
    ("tensor_astype", &["value", "dtype"]),
    ("tensor_get", &["value", "indices"]),
    ("tensor_requires_grad", &["value"]),
    ("tensor_detach", &["value"]),
    ("tensor_grad", &["loss", "target"]),
    (
        "tensor_conv2d",
        &["input", "weight", "bias", "stride", "padding"],
    ),
    (
        "nn_linear",
        &["in_features", "out_features", "bias", "seed"],
    ),
    ("nn_sequential", &["layers"]),
    ("nn_layer_norm", &["dim", "eps"]),
    ("nn_embedding", &["rows", "dims", "seed"]),
    (
        "nn_conv2d",
        &[
            "in_channels",
            "out_channels",
            "kernel",
            "stride",
            "padding",
            "seed",
        ],
    ),
    ("nn_attention", &["dim", "seed"]),
    ("nn_forward", &["layer", "x"]),
    ("nn_parameters", &["layer"]),
    ("nn_named_parameters", &["layer"]),
    ("nn_apply_grad", &["layer", "grads", "lr", "max_norm"]),
    (
        "nn_apply_adamw",
        &[
            "layer",
            "grads",
            "state",
            "step",
            "lr",
            "beta1",
            "beta2",
            "eps",
            "weight_decay",
        ],
    ),
    (
        "nn_apply_momentum",
        &["layer", "grads", "state", "lr", "momentum"],
    ),
    ("nn_parameters_to_lists", &["layer"]),
    ("nn_parameters_from_lists", &["layer", "entries"]),
    ("nn_optimizer_to_lists", &["state"]),
    ("nn_optimizer_from_lists", &["mapping"]),
    (
        "nn_optimizer",
        &[
            "kind",
            "lr",
            "beta1",
            "beta2",
            "eps",
            "weight_decay",
            "momentum",
        ],
    ),
    ("nn_optimizer_step", &["optimizer", "layer", "grads"]),
    ("nn_optimizer_state_dict", &["optimizer"]),
    ("nn_optimizer_load_state_dict", &["optimizer", "snapshot"]),
    ("nn_train", &["layer"]),
    ("nn_eval", &["layer"]),
    ("no_grad", &["callback"]),
    ("lr_warmup_cosine", &["step", "total", "base_lr", "warmup"]),
    ("loss_scale", &["loss", "factor"]),
    ("loss_unscale", &["grads", "factor"]),
    ("tensor_clip_grad_norm", &["grads", "max_norm"]),
    ("tensor_clip_grad_value", &["grads", "max_value"]),
    ("serialize", &["value"]),
    ("deserialize", &["text"]),
    ("round", &["number", "digits"]),
    ("slice", &["value", "start", "end"]),
    ("replace_literal", &["text", "from", "to"]),
    ("join", &["items", "separator"]),
    ("split", &["text", "separator"]),
    ("pad_left", &["text", "width", "fill"]),
    ("pad_right", &["text", "width", "fill"]),
    ("csv_parse", &["text", "delimiter"]),
    ("csv_stringify", &["rows", "delimiter"]),
];

impl Stdlib {
    pub fn install(vm: &mut Vm) {
        for (name, arity, function) in NATIVES {
            vm.register_native(name, *arity, *function);
        }
        for (name, min, max, function) in OPTIONAL_NATIVES {
            vm.register_native_range(name, *min, *max, *function);
        }
        for (name, params) in NATIVE_PARAMS {
            vm.set_native_params(name, params);
        }
        #[cfg(feature = "ai")]
        {
            vm.register_native("ai_load", 1, ai::load);
            vm.register_native("ai_forward", 2, ai::forward);
            vm.register_native_range("ai_generate", 4, 9, ai::generate);
        }
    }

    pub fn native_names() -> impl Iterator<Item = &'static str> {
        Self::native_signatures().map(|(name, _, _)| name)
    }

    /// Every registered native with its accepted arity range.
    pub fn native_signatures() -> impl Iterator<Item = (&'static str, u8, u8)> {
        NATIVES
            .iter()
            .map(|(name, arity, _)| (*name, *arity, *arity))
            .chain(
                OPTIONAL_NATIVES
                    .iter()
                    .map(|(name, min, max, _)| (*name, *min, *max)),
            )
            .chain(
                AI_NATIVES
                    .iter()
                    .map(|(name, arity, _)| (*name, *arity, *arity)),
            )
    }
}

/// Clamps a host blocking timeout to the VM's remaining wall-clock budget.
pub(crate) fn clamp_timeout(vm: &Vm, default: std::time::Duration) -> std::time::Duration {
    vm.deadline_remaining()
        .map_or(default, |remaining| remaining.min(default))
        .max(std::time::Duration::from_millis(1))
}

pub(crate) fn check_deadline(vm: &Vm) -> Result<(), RuntimeError> {
    if vm.deadline_expired() {
        Err(vm.timeout_error())
    } else {
        Ok(())
    }
}

pub(crate) const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;

/// Maps Arabic-Indic (U+0660..U+0669) and Extended Arabic-Indic (U+06F0..U+06F9)
/// digits to ASCII so numeric parsing and `is_digit` accept both scripts.
pub(crate) fn normalize_digits(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '\u{0660}'..='\u{0669}' => {
                char::from_u32(ch as u32 - 0x0660 + '0' as u32).unwrap_or(ch)
            }
            '\u{06F0}'..='\u{06F9}' => {
                char::from_u32(ch as u32 - 0x06F0 + '0' as u32).unwrap_or(ch)
            }
            other => other,
        })
        .collect()
}

pub(crate) fn check_text_size(vm: &Vm, text: &str, name: &str) -> Result<(), RuntimeError> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(vm.runtime_error(
            "CTX314",
            format!("{name} exceeds the 64 MiB text limit"),
            "النتيجة تتجاوز حد النص 64 ميغابايت",
        ));
    }
    Ok(())
}

pub(crate) fn type_error(vm: &Vm, message: &str) -> RuntimeError {
    vm.runtime_error("CTX302", message, "خطأ في نوع القيمة")
}

pub(crate) fn one<'a>(vm: &Vm, args: &'a [Value]) -> Result<&'a Value, RuntimeError> {
    args.first()
        .ok_or_else(|| vm.runtime_error("CTX302", "expected one argument", "متوقع وسيط واحد"))
}

fn native_pending(vm: &mut Vm, _args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(vm.alloc_pending_future())
}

fn native_cancel(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let Value::Obj(id) = one(vm, args)? else {
        return Err(type_error(vm, "cancel expects a future"));
    };
    Ok(Value::Bool(vm.cancel_future(*id)))
}

fn native_len(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
            Object::List(items) => Ok(Value::Int(items.len() as i64)),
            Object::Dict(entries) | Object::Set(entries) => Ok(Value::Int(entries.len() as i64)),
            Object::Native(native) => native
                .downcast_ref::<cortex_vm::Tensor>()
                .map(|tensor| Value::Int(tensor.shape().first().copied().unwrap_or(0) as i64))
                .ok_or_else(|| type_error(vm, "len expects a string, list or dict")),
            _ => Err(type_error(vm, "len expects a string, list or dict")),
        },
        _ => Err(type_error(vm, "len expects a string, list or dict")),
    }
}

fn native_str(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = vm.value_to_string(*one(vm, args)?);
    check_text_size(vm, &text, "str")?;
    Ok(vm.alloc_string(text))
}

fn native_int(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Int(value) => Ok(Value::Int(*value)),
        Value::Float(value) => {
            const LIMIT: f64 = 9_223_372_036_854_775_808.0;
            if !value.is_finite() {
                return Err(type_error(vm, "int cannot convert NaN or infinity"));
            }
            if *value >= LIMIT || *value < -LIMIT {
                return Err(vm.runtime_error(
                    "CTX301",
                    "integer overflow: float is outside the i64 range",
                    "تجاوز سعة العدد الصحيح: القيمة خارج نطاق i64",
                ));
            }
            Ok(Value::Int(*value as i64))
        }
        Value::Bool(value) => Ok(Value::Int(i64::from(*value))),
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => {
                let normalized = normalize_digits(text.trim());
                normalized.parse::<i64>().map(Value::Int).map_err(|_| {
                    type_error(vm, &format!("invalid integer string: \"{}\"", text.trim()))
                })
            }
            Object::Decimal(value) => {
                Ok(Value::Int(value.minor / 10i64.pow(u32::from(value.scale))))
            }
            _ => Err(type_error(vm, "int expects a number or string")),
        },
        _ => Err(type_error(vm, "int expects a number or string")),
    }
}

fn native_decimal(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = match one(vm, args)? {
        Value::Int(value) => DecimalValue::new(*value, 0),
        Value::Float(value) => DecimalValue::from_f64(*value),
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => DecimalValue::parse(text),
            Object::Decimal(value) => Some(*value),
            _ => None,
        },
        _ => None,
    };
    let value =
        value.ok_or_else(|| type_error(vm, "decimal expects a number or decimal string"))?;
    Ok(vm.alloc_object_value(Object::Decimal(value)))
}

fn native_decimal_from_parts(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let minor = match args.first() {
        Some(Value::Int(value)) => *value,
        _ => {
            return Err(type_error(
                vm,
                "decimal_from_parts expects an integer minor value",
            ));
        }
    };
    let scale = match args.get(1) {
        Some(Value::Int(value)) if (0..=18).contains(value) => *value as u8,
        _ => {
            return Err(type_error(
                vm,
                "decimal_from_parts expects a scale from 0 to 18",
            ));
        }
    };
    let value = DecimalValue::new(minor, scale)
        .ok_or_else(|| type_error(vm, "decimal_from_parts received an invalid scale"))?;
    Ok(vm.alloc_object_value(Object::Decimal(value)))
}

fn native_float(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Int(value) => Ok(Value::Float(*value as f64)),
        Value::Float(value) => Ok(Value::Float(*value)),
        Value::Bool(value) => Ok(Value::Float(if *value { 1.0 } else { 0.0 })),
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Str(text) => {
                let normalized = normalize_digits(text.trim());
                normalized.parse::<f64>().map(Value::Float).map_err(|_| {
                    type_error(vm, &format!("invalid float string: \"{}\"", text.trim()))
                })
            }
            Object::Decimal(value) => Ok(Value::Float(value.to_f64())),
            _ => Err(type_error(vm, "float expects a number or string")),
        },
        _ => Err(type_error(vm, "float expects a number or string")),
    }
}

fn native_bool(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(vm.is_truthy(*one(vm, args)?)))
}

fn native_type(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let name = vm.type_name(*one(vm, args)?);
    Ok(vm.alloc_string(name.to_string()))
}

fn native_error_code(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    error_field(vm, args, "code")
}

fn native_error_message(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    error_field(vm, args, "message")
}

fn native_error_kind(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *one(vm, args)?;
    if let Value::Obj(id) = value {
        match vm.heap_get(id).clone() {
            Object::Str(text) => {
                let code = text.split_once(':').map_or(text.as_str(), |(code, _)| code);
                let kind = cortex_vm::error::kind_for_code(code.trim());
                return Ok(vm.alloc_string(kind.to_string()));
            }
            Object::Dict(_) => {
                let kind = vm.heap_text(id, "kind");
                let code = vm.heap_text(id, "code");
                if let Some(kind) = kind {
                    return Ok(vm.alloc_string(kind));
                }
                if let Some(code) = code {
                    let kind = cortex_vm::error::kind_for_code(code.trim());
                    return Ok(vm.alloc_string(kind.to_string()));
                }
            }
            _ => {}
        }
    }
    Err(type_error(
        vm,
        "error_kind expects a caught error (text or dict)",
    ))
}

fn native_error_cause(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *one(vm, args)?;
    if let Value::Obj(id) = value {
        match vm.heap_get(id) {
            // A plain or re-raised error carries no cause.
            Object::Str(_) => return Ok(Value::Null),
            Object::Dict(_) => return Ok(vm.heap_field(id, "cause").unwrap_or(Value::Null)),
            _ => {}
        }
    }
    Err(type_error(
        vm,
        "error_cause expects a caught error (text or dict)",
    ))
}

/// Backs `throw value from cause`: normalizes the thrown value into a dict
/// error that keeps its code and carries the cause for `error_cause`.
fn native_raise_from(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *one(vm, args)?;
    let cause = *args.get(1).unwrap_or(&Value::Null);
    let (code, message, data) = match value {
        Value::Obj(id) => match vm.heap_get(id).clone() {
            Object::Str(text) => match text.split_once(':') {
                Some((code, message)) if code.trim().starts_with("CTX") => (
                    code.trim().to_string(),
                    message.trim().to_string(),
                    Value::Null,
                ),
                _ => ("CTX307".to_string(), text, Value::Null),
            },
            Object::Dict(_) => (
                vm.heap_text(id, "code")
                    .unwrap_or_else(|| "CTX307".to_string()),
                vm.heap_text(id, "message")
                    .unwrap_or_else(|| vm.value_to_string(value)),
                vm.heap_field(id, "data").unwrap_or(Value::Null),
            ),
            _ => ("CTX307".to_string(), vm.value_to_string(value), value),
        },
        _ => ("CTX307".to_string(), vm.value_to_string(value), value),
    };
    let Some(code) = cortex_vm::error::throw_code(code.trim()) else {
        return Err(type_error(
            vm,
            &format!("unknown error code '{}' for throw ... from", code.trim()),
        ));
    };
    let kind = match value {
        Value::Obj(id) => vm
            .heap_field(id, "kind")
            .map(|kind| vm.value_to_string(kind)),
        _ => None,
    }
    .unwrap_or_else(|| cortex_vm::error::kind_for_code(code).to_string());
    let entries = vec![
        (
            vm.alloc_string("code".to_string()),
            vm.alloc_string(code.to_string()),
        ),
        (
            vm.alloc_string("message".to_string()),
            vm.alloc_string(message),
        ),
        (vm.alloc_string("kind".to_string()), vm.alloc_string(kind)),
        (vm.alloc_string("data".to_string()), data),
        (vm.alloc_string("cause".to_string()), cause),
    ];
    Ok(vm.alloc_object_value(Object::Dict(DictValue::new(entries))))
}

fn native_error_data(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let value = *one(vm, args)?;
    if let Value::Obj(id) = value {
        match vm.heap_get(id) {
            // A plain or re-raised error carries no data.
            Object::Str(_) => return Ok(Value::Null),
            Object::Dict(_) => return Ok(vm.heap_field(id, "data").unwrap_or(Value::Null)),
            _ => {}
        }
    }
    Err(type_error(
        vm,
        "error_data expects a caught error (text or dict)",
    ))
}

/// Runtime errors caught by `try/catch` are text today, but a program may also
/// throw a dict. Both forms expose a code and a message without string parsing.
fn error_field(vm: &mut Vm, args: &[Value], field: &str) -> Result<Value, RuntimeError> {
    let value = *one(vm, args)?;
    if let Value::Obj(id) = value {
        match vm.heap_get(id).clone() {
            Object::Str(text) => {
                let (code, message) = match text.split_once(':') {
                    Some((code, message)) => (code.trim(), message.trim()),
                    None => (text.trim(), ""),
                };
                let out = if field == "code" { code } else { message };
                return Ok(vm.alloc_string(out.to_string()));
            }
            Object::Dict(_) => {
                let key = vm.alloc_string(field.to_string());
                if let Some(value) = vm.dict_get(id, key) {
                    // The API promises text, so a malformed dict cannot leak a
                    // number or list out of error_code/error_message.
                    let text = vm.value_to_string(value);
                    return Ok(vm.alloc_string(text));
                }
            }
            _ => {}
        }
    }
    Err(type_error(
        vm,
        "error_code/error_message expect a caught error (text or dict)",
    ))
}

fn native_abs(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    match one(vm, args)? {
        Value::Int(value) => value.checked_abs().map(Value::Int).ok_or_else(|| {
            vm.runtime_error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح")
        }),
        Value::Float(value) => Ok(Value::Float(value.abs())),
        Value::Obj(id) => match vm.heap_get(*id) {
            Object::Decimal(value) => value
                .minor
                .checked_abs()
                .and_then(|minor| DecimalValue::new(minor, value.scale))
                .map(|value| vm.alloc_object_value(Object::Decimal(value)))
                .ok_or_else(|| {
                    vm.runtime_error("CTX301", "decimal overflow", "تجاوز سعة العدد العشري")
                }),
            _ => Err(type_error(vm, "abs expects a number")),
        },
        _ => Err(type_error(vm, "abs expects a number")),
    }
}

fn native_recursion_limit(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let limit = match one(vm, args)? {
        Value::Int(value) if *value >= 1 => *value as usize,
        Value::Int(_) => {
            return Err(vm.runtime_error(
                "CTX302",
                "recursion_limit expects a positive integer",
                "recursion_limit يتوقع عددًا صحيحًا موجبًا",
            ));
        }
        _ => return Err(type_error(vm, "recursion_limit expects an integer")),
    };
    let previous = vm.max_call_depth();
    vm.set_max_call_depth(limit);
    Ok(Value::Int(previous as i64))
}

fn native_min(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    min_max(vm, args, true)
}

fn native_max(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    min_max(vm, args, false)
}

fn min_max(vm: &Vm, args: &[Value], minimum: bool) -> Result<Value, RuntimeError> {
    let (Some(left), Some(right)) = (args.first(), args.get(1)) else {
        return Err(vm.runtime_error("CTX302", "expected two arguments", "متوقع وسيطان"));
    };
    let has_decimal = [*left, *right].into_iter().any(
        |value| matches!(value, Value::Obj(id) if matches!(vm.heap_get(id), Object::Decimal(_))),
    );
    if has_decimal {
        let (a, b) = numbers(vm, *left, *right)?;
        let take_left = if minimum { a <= b } else { a >= b };
        return Ok(if take_left { *left } else { *right });
    }
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => {
            let value = if minimum { *a.min(b) } else { *a.max(b) };
            Ok(Value::Int(value))
        }
        _ => {
            let (a, b) = numbers(vm, *left, *right)?;
            Ok(Value::Float(if minimum { a.min(b) } else { a.max(b) }))
        }
    }
}

fn native_conditional(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let condition = args.first().copied().unwrap_or(Value::Null);
    let branch = if vm.is_truthy(condition) {
        args.get(1).copied()
    } else {
        args.get(2).copied()
    };
    match branch {
        Some(branch) => vm.call_value(branch, Vec::new()),
        None => Err(type_error(vm, "_conditional expects three arguments")),
    }
}

fn native_range(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let (start, end) = match args {
        [Value::Int(end)] => (0, *end),
        [Value::Int(start), Value::Int(end)] => (*start, *end),
        _ => return Err(type_error(vm, "range expects one or two integers")),
    };
    let count = end.saturating_sub(start);
    if count < 0 {
        return Ok(vm.alloc_object_value(Object::List(Vec::new())));
    }
    if count > 1_000_000 {
        return Err(vm.runtime_error(
            "CTX314",
            "range exceeds the 1000000 item limit",
            "النطاق يتجاوز حد 1000000 عنصر",
        ));
    }
    let items = (start..end).map(Value::Int).collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

fn native_range_inclusive(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let (start, end) = match args {
        [Value::Int(start), Value::Int(end)] => (*start, *end),
        _ => return Err(type_error(vm, "range_inclusive expects two integers")),
    };
    if end < start {
        return Ok(vm.alloc_object_value(Object::List(Vec::new())));
    }
    let count = end.saturating_sub(start).saturating_add(1);
    if count > 1_000_000 {
        return Err(vm.runtime_error(
            "CTX314",
            "range exceeds the 1000000 item limit",
            "النطاق يتجاوز حد 1000000 عنصر",
        ));
    }
    let items = (start..=end).map(Value::Int).collect();
    Ok(vm.alloc_object_value(Object::List(items)))
}

fn native_print(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = vm.value_to_string(*one(vm, args)?);
    vm.write_output(&text);
    Ok(Value::Null)
}

pub(crate) fn text_arg(
    vm: &Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<String, RuntimeError> {
    match args.get(index) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Str(text) => Ok(text.clone()),
            _ => Err(type_error(vm, &format!("{name} expects strings"))),
        },
        _ => Err(type_error(vm, &format!("{name} expects strings"))),
    }
}

fn regex_arg(vm: &Vm, args: &[Value], index: usize) -> Result<regex::Regex, RuntimeError> {
    let pattern = text_arg(vm, args, index, "regex")?;
    regex::Regex::new(&pattern).map_err(|error| {
        let message = error.to_string();
        let detail = message
            .lines()
            .find_map(|line| line.trim().strip_prefix("error:").map(str::trim))
            .unwrap_or("invalid pattern");
        vm.runtime_error(
            "CTX305",
            format!("invalid regular expression: {detail}"),
            "تعبير نمطي غير صالح",
        )
    })
}

fn native_matches(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "matches")?;
    let pattern = regex_arg(vm, args, 1)?;
    Ok(Value::Bool(pattern.is_match(&text)))
}

fn native_find(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "find")?;
    let pattern = regex_arg(vm, args, 1)?;
    Ok(match pattern.find(&text) {
        Some(found) => vm.alloc_string(found.as_str().to_string()),
        None => Value::Null,
    })
}

fn native_replace(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "replace")?;
    let pattern = regex_arg(vm, args, 1)?;
    let replacement = text_arg(vm, args, 2, "replace")?;
    let result = pattern.replace_all(&text, replacement.as_str()).to_string();
    check_text_size(vm, &result, "replace")?;
    Ok(vm.alloc_string(result))
}

fn native_replace_literal(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let text = text_arg(vm, args, 0, "replace_literal")?;
    let from = text_arg(vm, args, 1, "replace_literal")?;
    let to = text_arg(vm, args, 2, "replace_literal")?;
    if from.is_empty() {
        return Ok(vm.alloc_string(text));
    }
    let result = text.replace(&from, &to);
    check_text_size(vm, &result, "replace_literal")?;
    Ok(vm.alloc_string(result))
}

fn numeric_value(vm: &Vm, value: Value) -> Option<f64> {
    match value {
        Value::Int(value) => Some(value as f64),
        Value::Float(value) => Some(value),
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Decimal(value) => Some(value.to_f64()),
            _ => None,
        },
        _ => None,
    }
}

fn numbers(vm: &Vm, left: Value, right: Value) -> Result<(f64, f64), RuntimeError> {
    match (numeric_value(vm, left), numeric_value(vm, right)) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(type_error(vm, "expected numbers")),
    }
}

fn assertion_message(
    vm: &Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<String, RuntimeError> {
    match args.get(index) {
        None => Ok(String::new()),
        Some(_) => text_arg(vm, args, index, name),
    }
}

fn native_assert(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let message = assertion_message(vm, args, 1, "assert")?;
    match args.first() {
        Some(Value::Bool(true)) => Ok(Value::Null),
        Some(Value::Bool(false)) => {
            let detail = if message.is_empty() {
                "assertion failed".to_string()
            } else {
                format!("assertion failed: {message}")
            };
            Err(vm.runtime_error("CTX306", detail, "فشل التحقق"))
        }
        Some(_) => Err(type_error(vm, "assert expects a boolean")),
        None => Err(vm.runtime_error("CTX302", "assert expects one argument", "متوقع وسيط واحد")),
    }
}

fn native_assert_eq(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let Some(left) = args.first().copied() else {
        return Err(vm.runtime_error("CTX302", "assert_eq expects two arguments", "متوقع وسيطان"));
    };
    let Some(right) = args.get(1).copied() else {
        return Err(vm.runtime_error("CTX302", "assert_eq expects two arguments", "متوقع وسيطان"));
    };
    let message = assertion_message(vm, args, 2, "assert_eq")?;
    if vm.values_equal(left, right) {
        Ok(Value::Null)
    } else {
        let left_text = vm.value_to_string(left);
        let right_text = vm.value_to_string(right);
        let detail = if message.is_empty() {
            format!("assert_eq failed: {left_text} != {right_text}")
        } else {
            format!("assert_eq failed: {message}: {left_text} != {right_text}")
        };
        let arabic = if message.is_empty() {
            format!("فشل assert_eq: {left_text} != {right_text}")
        } else {
            format!("فشل assert_eq: {message}: {left_text} != {right_text}")
        };
        Err(vm.runtime_error("CTX306", detail, arabic))
    }
}

#[cfg(test)]
mod tests {
    use super::Stdlib;

    #[test]
    fn read_key_accepts_an_optional_timeout() {
        let signature = Stdlib::native_signatures()
            .find(|(name, _, _)| *name == "read_key")
            .unwrap();
        assert_eq!(signature, ("read_key", 0, 1));
    }
}
