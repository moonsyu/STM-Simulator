typedef enum e_elc_event
{
    ELC_EVENT_NONE = 0,
    ELC_EVENT_ICU_IRQ0 = 0x1,
    ELC_EVENT_ICU_IRQ1 = 0x2,
    ELC_EVENT_ICU_IRQ2 = 0x3,
    ELC_EVENT_ICU_IRQ3 = 0x4,
    ELC_EVENT_ICU_IRQ4 = 0x5,
    ELC_EVENT_ICU_IRQ5 = 0x6,
    ELC_EVENT_ICU_IRQ6 = 0x7,
    ELC_EVENT_ICU_IRQ7 = 0x8,
    ELC_EVENT_ICU_IRQ8 = 0x9,
    ELC_EVENT_ICU_IRQ9 = 0xA,
    ELC_EVENT_ICU_IRQ10 = 0xB,
    ELC_EVENT_ICU_IRQ11 = 0xC,
    ELC_EVENT_ICU_IRQ12 = 0xD,
    ELC_EVENT_ICU_IRQ13 = 0xE,
    ELC_EVENT_ICU_IRQ14 = 0xF,
    ELC_EVENT_ICU_IRQ15 = 0x10,
    ELC_EVENT_DMAC0_INT = 0x20,
    ELC_EVENT_DMAC1_INT = 0x21,
    ELC_EVENT_DMAC2_INT = 0x22,
    ELC_EVENT_DMAC3_INT = 0x23,
    ELC_EVENT_DMAC4_INT = 0x24,
    ELC_EVENT_DMAC5_INT = 0x25,
    ELC_EVENT_DMAC6_INT = 0x26,
    ELC_EVENT_DMAC7_INT = 0x27,
    ELC_EVENT_DTC_COMPLETE = 0x29,
    ELC_EVENT_AGT0_INT = 0x40,
    ELC_EVENT_AGT1_INT = 0x43,
    ELC_EVENT_AGT2_INT = 0x46,
    ELC_EVENT_AGT3_INT = 0x49,
    ELC_EVENT_AGT4_INT = 0x4C,
    ELC_EVENT_AGT5_INT = 0x4F,
    ELC_EVENT_ELC_SOFTWARE_EVENT_0 = 0xB5,
    ELC_EVENT_ELC_SOFTWARE_EVENT_1 = 0xB6,
    ELC_EVENT_GPT1_COUNTER_OVERFLOW = 0xCF,
    ELC_EVENT_GPT2_COUNTER_OVERFLOW = 0xD8,
    ELC_EVENT_GPT4_COUNTER_OVERFLOW = 0xEA,
    ELC_EVENT_GPT5_COUNTER_OVERFLOW = 0xF3,
    ELC_EVENT_GPT6_COUNTER_OVERFLOW = 0xFC,
    ELC_EVENT_GPT7_COUNTER_OVERFLOW = 0x105,
    ELC_EVENT_ADC0_SCAN_END = 0x160,
    ELC_EVENT_SCI0_RXI = 0x180,
    ELC_EVENT_SCI0_TXI = 0x181,
    ELC_EVENT_SCI0_TEI = 0x182,
    ELC_EVENT_SCI0_ERI = 0x183,
    ELC_EVENT_SCI1_RXI = 0x186,
    ELC_EVENT_SCI1_TXI = 0x187,
    ELC_EVENT_SCI1_TEI = 0x188,
    ELC_EVENT_SCI1_ERI = 0x189,
    ELC_EVENT_SCI2_RXI = 0x18C,
    ELC_EVENT_SCI2_TXI = 0x18D,
    ELC_EVENT_SCI2_TEI = 0x18E,
    ELC_EVENT_SCI2_ERI = 0x18F,
    ELC_EVENT_SCI3_RXI = 0x192,
    ELC_EVENT_SCI3_TXI = 0x193,
    ELC_EVENT_SCI3_TEI = 0x194,
    ELC_EVENT_SCI3_ERI = 0x195,
    ELC_EVENT_SCI4_RXI = 0x198,
    ELC_EVENT_SCI4_TXI = 0x199,
    ELC_EVENT_SCI4_TEI = 0x19A,
    ELC_EVENT_SCI4_ERI = 0x19B,
    ELC_EVENT_SCI9_RXI = 0x1B6,
    ELC_EVENT_SCI9_TXI = 0x1B7,
    ELC_EVENT_SCI9_TEI = 0x1B8,
    ELC_EVENT_SCI9_ERI = 0x1B9,
} elc_event_t;
typedef enum e_elc_peripheral
{
    ELC_PERIPHERAL_GPT_A = 0,
    ELC_PERIPHERAL_GPT_B = 1,
    ELC_PERIPHERAL_GPT_C = 2,
    ELC_PERIPHERAL_GPT_D = 3,
    ELC_PERIPHERAL_GPT_E = 4,
    ELC_PERIPHERAL_GPT_F = 5,
    ELC_PERIPHERAL_GPT_G = 6,
    ELC_PERIPHERAL_GPT_H = 7,
    ELC_PERIPHERAL_ADC0 = 8,
    ELC_PERIPHERAL_ADC0_B = 9,
    ELC_PERIPHERAL_DAC0 = 12,
    ELC_PERIPHERAL_IOPORT1 = 14,
    ELC_PERIPHERAL_IOPORT2 = 15,
    ELC_PERIPHERAL_IOPORT3 = 16,
    ELC_PERIPHERAL_IOPORT4 = 17,
} elc_peripheral_t;
typedef enum e_elc_software_event
{
    ELC_SOFTWARE_EVENT_0 = 0,
    ELC_SOFTWARE_EVENT_1 = 1,
} elc_software_event_t;
#define ELC_PERIPHERAL_NUM (18U)
typedef struct st_elc_cfg { elc_event_t link[18]; void * p_extend; } elc_cfg_t;
typedef struct st_elc_instance_ctrl { uint32_t open; void * p_context; } elc_instance_ctrl_t;
typedef struct st_elc_instance { elc_instance_ctrl_t * p_ctrl; const elc_cfg_t * p_cfg; void * p_api; } elc_instance_t;
typedef enum e_transfer_mode
{
    TRANSFER_MODE_NORMAL = 0,
    TRANSFER_MODE_REPEAT = 1,
    TRANSFER_MODE_BLOCK = 2,
    TRANSFER_MODE_REPEAT_BLOCK = 3,
} transfer_mode_t;
typedef enum e_transfer_size
{
    TRANSFER_SIZE_1_BYTE = 0,
    TRANSFER_SIZE_2_BYTE = 1,
    TRANSFER_SIZE_4_BYTE = 2,
    TRANSFER_SIZE_8_BYTE = 3,
} transfer_size_t;
typedef enum e_transfer_addr_mode
{
    TRANSFER_ADDR_MODE_FIXED = 0,
    TRANSFER_ADDR_MODE_OFFSET = 1,
    TRANSFER_ADDR_MODE_INCREMENTED = 2,
    TRANSFER_ADDR_MODE_DECREMENTED = 3,
} transfer_addr_mode_t;
typedef enum e_transfer_repeat_area
{
    TRANSFER_REPEAT_AREA_DESTINATION = 0,
    TRANSFER_REPEAT_AREA_SOURCE = 1,
} transfer_repeat_area_t;
typedef enum e_transfer_chain_mode
{
    TRANSFER_CHAIN_MODE_DISABLED = 0,
    TRANSFER_CHAIN_MODE_EACH = 2,
    TRANSFER_CHAIN_MODE_END = 3,
} transfer_chain_mode_t;
typedef enum e_transfer_irq
{
    TRANSFER_IRQ_END = 0,
    TRANSFER_IRQ_EACH = 1,
} transfer_irq_t;
typedef enum e_transfer_start_mode
{
    TRANSFER_START_MODE_SINGLE = 0,
    TRANSFER_START_MODE_REPEAT = 1,
} transfer_start_mode_t;
typedef struct st_transfer_callback_args_t { void * p_context; } transfer_callback_args_t;
typedef struct st_dmac_callback_args_t { void * p_context; } dmac_callback_args_t;
typedef struct st_transfer_properties { uint32_t block_count_max; uint32_t block_count_remaining; uint32_t transfer_length_max; uint32_t transfer_length_remaining; } transfer_properties_t;
typedef struct st_fsp_interp_transfer_settings { transfer_addr_mode_t dest_addr_mode; transfer_repeat_area_t repeat_area; transfer_irq_t irq; transfer_chain_mode_t chain_mode; transfer_addr_mode_t src_addr_mode; transfer_size_t size; transfer_mode_t mode; } FSP_INTERP_TRANSFER_SETTINGS;
typedef struct st_transfer_info { FSP_INTERP_TRANSFER_SETTINGS transfer_settings_word_b; const void * p_src; void * p_dest; uint16_t num_blocks; uint16_t length; } transfer_info_t;
typedef struct st_transfer_cfg { transfer_info_t * p_info; const void * p_extend; } transfer_cfg_t;
typedef struct st_transfer_instance { void * p_ctrl; const transfer_cfg_t * p_cfg; void * p_api; } transfer_instance_t;
typedef struct st_dtc_extended_cfg { IRQn_Type activation_source; } dtc_extended_cfg_t;
typedef struct st_dtc_instance_ctrl { uint32_t open; IRQn_Type irq; } dtc_instance_ctrl_t;
typedef struct st_dmac_extended_cfg { uint8_t channel; IRQn_Type irq; uint8_t ipl; int32_t offset; uint16_t src_buffer_size; elc_event_t activation_source; void * p_context; } dmac_extended_cfg_t;
typedef struct st_dmac_instance_ctrl { uint32_t open; } dmac_instance_ctrl_t;
typedef struct st_adc_info { const void * p_address; uint32_t length; transfer_size_t transfer_size; elc_peripheral_t elc_peripheral; elc_event_t elc_event; uint32_t calibration_data; uint16_t room_calibration_data; uint16_t low_calibration_data; int16_t slope_microvolts; } adc_info_t;
#define DTC_MAX_NORMAL_TRANSFER_LENGTH (0x10000)
#define DTC_MAX_REPEAT_TRANSFER_LENGTH (0x100)
#define DTC_MAX_BLOCK_TRANSFER_LENGTH (0x100)
#define DTC_MAX_BLOCK_COUNT (0x10000)
#define DMAC_MAX_NORMAL_TRANSFER_LENGTH (0xFFFF)
#define DMAC_MAX_REPEAT_TRANSFER_LENGTH (0x400)
#define DMAC_MAX_BLOCK_TRANSFER_LENGTH (0x400)
#define DMAC_MAX_REPEAT_COUNT (0x10000)
#define DMAC_MAX_BLOCK_COUNT (0x10000)
#define FSP_ERR_IP_CHANNEL_NOT_PRESENT ((fsp_err_t) 1402)