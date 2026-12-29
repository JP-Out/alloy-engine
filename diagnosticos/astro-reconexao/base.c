/* Base A50 de mentira para o PipeWire isolado de ensaio.sh. Nenhum aparelho é tocado.
 *
 * Repete a ordem do WirePlumber quando uma placa USB chega: exporta o Device com o
 * perfil desligado e sem rotas e, depois, ativa o perfil 1, com as três rotas e nós.
 * Encerrar o processo tira tudo do grafo, como tirar o cabo. */
#include <errno.h>
#include <signal.h>
#include <stdio.h>

#include <pipewire/pipewire.h>
#include <spa/monitor/device.h>
#include <spa/monitor/utils.h>
#include <spa/param/param.h>
#include <spa/param/profile.h>
#include <spa/param/route.h>
#include <spa/pod/builder.h>

static const struct {
	const char *profile, *class, *channels, *position, *pcm;
	uint32_t direction;
	int device;
} OUTPUTS[] = {
	{ "stereo-game", "Audio/Sink", "2", "[ FL FR ]", "hw:0,1,0", SPA_DIRECTION_OUTPUT, 4 },
	{ "stereo-chat", "Audio/Sink", "2", "[ FL FR ]", "hw:0,0,0", SPA_DIRECTION_OUTPUT, 5 },
	{ "mono-chat", "Audio/Source", "1", "[ MONO ]", "hw:0,0,0", SPA_DIRECTION_INPUT, 6 },
};

static struct {
	struct pw_main_loop *loop;
	struct pw_core *core;
	struct pw_proxy *exported;
	struct spa_source *timer;
	struct spa_device device;
	struct spa_hook_list hooks;
	struct spa_param_info params[2];
	int profile;
} base;

static void emit_info(uint64_t mask)
{
	struct spa_device_info info = SPA_DEVICE_INFO_INIT();
	info.change_mask = mask;
	info.params = base.params;
	info.n_params = SPA_N_ELEMENTS(base.params);
	spa_device_emit_info(&base.hooks, &info);
}

static int add_listener(void *object, struct spa_hook *listener,
		const struct spa_device_events *events, void *data)
{
	struct spa_hook_list save;
	spa_hook_list_isolate(&base.hooks, &save, listener, events, data);
	emit_info(SPA_DEVICE_CHANGE_MASK_PARAMS);
	spa_hook_list_join(&base.hooks, &save);
	return 0;
}

static int device_sync(void *object, int seq)
{
	spa_device_emit_result(&base.hooks, seq, 0, 0, NULL);
	return 0;
}

static int enum_params(void *object, int seq, uint32_t id, uint32_t start, uint32_t num,
		const struct spa_pod *filter)
{
	uint32_t total = id == SPA_PARAM_Profile ? 1 :
		id == SPA_PARAM_Route && base.profile ? SPA_N_ELEMENTS(OUTPUTS) : 0;
	for (uint32_t i = start; i < total && i - start < num; i++) {
		uint8_t buffer[1024];
		struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, sizeof(buffer));
		struct spa_result_device_params result = { .id = id, .index = i, .next = i + 1 };
		if (id == SPA_PARAM_Profile)
			result.param = spa_pod_builder_add_object(&b,
				SPA_TYPE_OBJECT_ParamProfile, id,
				SPA_PARAM_PROFILE_index, SPA_POD_Int(base.profile));
		else
			result.param = spa_pod_builder_add_object(&b,
				SPA_TYPE_OBJECT_ParamRoute, id,
				SPA_PARAM_ROUTE_index, SPA_POD_Int(i == 2),
				SPA_PARAM_ROUTE_direction, SPA_POD_Id(OUTPUTS[i].direction),
				SPA_PARAM_ROUTE_device, SPA_POD_Int(OUTPUTS[i].device),
				SPA_PARAM_ROUTE_available,
					SPA_POD_Id(SPA_PARAM_AVAILABILITY_unknown));
		spa_device_emit_result(&base.hooks, seq, 0, SPA_RESULT_TYPE_DEVICE_PARAMS, &result);
	}
	return 0;
}

static int set_param(void *object, uint32_t id, uint32_t flags, const struct spa_pod *param)
{
	return -ENOTSUP;
}

static const struct spa_device_methods METHODS = {
	SPA_VERSION_DEVICE_METHODS,
	.add_listener = add_listener,
	.sync = device_sync,
	.enum_params = enum_params,
	.set_param = set_param,
};

static void activate(void *data, uint64_t expirations)
{
	uint32_t id = pw_proxy_get_bound_id(base.exported);
	base.profile = 1;
	for (size_t i = 0; i < SPA_N_ELEMENTS(OUTPUTS); i++) {
		struct pw_properties *props = pw_properties_new(
			"factory.name", "support.null-audio-sink",
			"device.api", "alsa",
			"node.name", OUTPUTS[i].profile,
			"media.class", OUTPUTS[i].class,
			"device.profile.name", OUTPUTS[i].profile,
			"api.alsa.path", OUTPUTS[i].pcm,
			"audio.channels", OUTPUTS[i].channels,
			"audio.position", OUTPUTS[i].position,
			/* O monitor passa a ter o volume da saída, para medir o que se ouve. */
			"monitor.channel-volumes", "true", NULL);
		pw_properties_setf(props, "device.id", "%u", id);
		pw_properties_setf(props, "card.profile.device", "%d", OUTPUTS[i].device);
		pw_core_create_object(base.core, "adapter", PW_TYPE_INTERFACE_Node,
			PW_VERSION_NODE, &props->dict, 0);
		pw_properties_free(props);
	}
	/* Como o ACP: um parâmetro novo inverte SERIAL e só avisa pelo info. */
	for (size_t i = 0; i < SPA_N_ELEMENTS(base.params); i++)
		base.params[i].flags ^= SPA_PARAM_INFO_SERIAL;
	emit_info(SPA_DEVICE_CHANGE_MASK_PARAMS);
}

static void bound(void *data, uint32_t id)
{
	struct timespec delay = { .tv_nsec = 300 * SPA_NSEC_PER_MSEC };
	pw_loop_update_timer(pw_main_loop_get_loop(base.loop), base.timer, &delay, NULL, false);
}

static const struct pw_proxy_events PROXY = { PW_VERSION_PROXY_EVENTS, .bound = bound };

static void quit(void *data, int signal)
{
	pw_main_loop_quit(base.loop);
}

int main(int argc, char *argv[])
{
	struct spa_hook listener;
	pw_init(&argc, &argv);
	if (argc != 2) {
		fprintf(stderr, "uso: base <device.bus-path>\n");
		return 2;
	}
	base.loop = pw_main_loop_new(NULL);
	struct pw_loop *loop = pw_main_loop_get_loop(base.loop);
	base.core = pw_context_connect(pw_context_new(loop, NULL, 0), NULL, 0);
	if (base.core == NULL) {
		perror("PipeWire isolado");
		return 1;
	}
	base.params[0] = SPA_PARAM_INFO(SPA_PARAM_Profile, SPA_PARAM_INFO_READWRITE);
	base.params[1] = SPA_PARAM_INFO(SPA_PARAM_Route, SPA_PARAM_INFO_READWRITE);
	spa_hook_list_init(&base.hooks);
	base.device.iface = SPA_INTERFACE_INIT(SPA_TYPE_INTERFACE_Device,
		SPA_VERSION_DEVICE, &METHODS, &base);
	struct spa_dict_item items[] = {
		{ "media.class", "Audio/Device" },
		{ "device.name", "alloy-test-a50" },
		{ "device.api", "alsa" },
		{ "device.bus", "usb" },
		{ "device.vendor.id", "0x9886" },
		{ "device.product.id", "0x002c" },
		{ "api.alsa.card", "0" },
		{ "device.bus-path", argv[1] },
	};
	base.timer = pw_loop_add_timer(loop, activate, NULL);
	pw_loop_add_signal(loop, SIGTERM, quit, NULL);
	base.exported = pw_core_export(base.core, SPA_TYPE_INTERFACE_Device,
		&SPA_DICT_INIT_ARRAY(items), &base.device, 0);
	pw_proxy_add_listener(base.exported, &listener, &PROXY, NULL);
	pw_main_loop_run(base.loop);
	pw_core_disconnect(base.core);
	return 0;
}
