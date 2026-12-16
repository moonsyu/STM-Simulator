#define CAN_DATA_BUFFER_LENGTH (8)
#define FSP_ERR_CAN_DATA_UNAVAILABLE (60000)
#define FSP_ERR_CAN_MODE_SWITCH_FAILED (60001)
#define FSP_ERR_CAN_INIT_FAILED (60002)
#define FSP_ERR_CAN_TRANSMIT_NOT_READY (60003)
#define FSP_ERR_CAN_RECEIVE_MAILBOX (60004)
#define FSP_ERR_CAN_TRANSMIT_MAILBOX (60005)
#define FSP_ERR_CAN_MESSAGE_LOST (60006)
#define FSP_ERR_CAN_TRANSMIT_FIFO_FULL (60007)
typedef enum e_can_event
{
    CAN_EVENT_ERR_WARNING = 0x0002,
    CAN_EVENT_ERR_PASSIVE = 0x0004,
    CAN_EVENT_ERR_BUS_OFF = 0x0008,
    CAN_EVENT_BUS_RECOVERY = 0x0010,
    CAN_EVENT_MAILBOX_MESSAGE_LOST = 0x0020,
    CAN_EVENT_ERR_BUS_LOCK = 0x0080,
    CAN_EVENT_ERR_CHANNEL = 0x0100,
    CAN_EVENT_TX_ABORTED = 0x0200,
    CAN_EVENT_RX_COMPLETE = 0x0400,
    CAN_EVENT_TX_COMPLETE = 0x0800,
    CAN_EVENT_ERR_GLOBAL = 0x1000,
    CAN_EVENT_TX_FIFO_EMPTY = 0x2000,
    CAN_EVENT_FIFO_MESSAGE_LOST = 0x4000,
} can_event_t;
typedef enum e_can_operation_mode
{
    CAN_OPERATION_MODE_NORMAL = 0,
    CAN_OPERATION_MODE_RESET = 1,
    CAN_OPERATION_MODE_HALT = 2,
    CAN_OPERATION_MODE_SLEEP = 5,
    CAN_OPERATION_MODE_GLOBAL_OPERATION = 0x80,
    CAN_OPERATION_MODE_GLOBAL_RESET = 0x81,
    CAN_OPERATION_MODE_GLOBAL_HALT = 0x82,
    CAN_OPERATION_MODE_GLOBAL_SLEEP = 0x85,
} can_operation_mode_t;
typedef enum e_can_test_mode
{
    CAN_TEST_MODE_DISABLED = 0,
    CAN_TEST_MODE_LISTEN = 3,
    CAN_TEST_MODE_LOOPBACK_EXTERNAL = 5,
    CAN_TEST_MODE_LOOPBACK_INTERNAL = 7,
    CAN_TEST_MODE_INTERNAL_BUS = 0x80,
} can_test_mode_t;
typedef struct st_can_info { uint32_t status; uint32_t rx_mb_status; uint32_t rx_fifo_status; uint8_t error_count_transmit; uint8_t error_count_receive; uint32_t error_code; } can_info_t;
typedef enum e_can_id_mode
{
    CAN_ID_MODE_STANDARD = 0,
    CAN_ID_MODE_EXTENDED = 1,
} can_id_mode_t;
typedef enum e_can_frame_type
{
    CAN_FRAME_TYPE_DATA = 0,
    CAN_FRAME_TYPE_REMOTE = 1,
} can_frame_type_t;
typedef struct st_can_bit_timing_cfg { uint32_t baud_rate_prescaler; uint32_t time_segment_1; uint32_t time_segment_2; uint32_t synchronization_jump_width; } can_bit_timing_cfg_t;
typedef struct st_can_frame { uint32_t id; can_id_mode_t id_mode; can_frame_type_t type; uint8_t data_length_code; uint32_t options; uint8_t data[CAN_DATA_BUFFER_LENGTH]; } can_frame_t;
typedef struct st_can_callback_args { uint32_t channel; can_event_t event; uint32_t error; uint32_t mailbox; uint32_t buffer; void * p_context; can_frame_t frame; } can_callback_args_t;
typedef struct st_can_cfg { uint32_t channel; can_bit_timing_cfg_t * p_bit_timing; void (*p_callback)(can_callback_args_t *); void * p_context; const void * p_extend; uint8_t ipl; IRQn_Type error_irq; IRQn_Type rx_irq; IRQn_Type tx_irq; } can_cfg_t;
typedef void can_ctrl_t;
typedef struct st_can_api { fsp_err_t (*open)(can_ctrl_t * p_ctrl, const can_cfg_t * p_cfg); fsp_err_t (*write)(can_ctrl_t * p_ctrl, uint32_t buffer_number, can_frame_t * p_frame); fsp_err_t (*read)(can_ctrl_t * p_ctrl, uint32_t buffer_number, can_frame_t * p_frame); fsp_err_t (*close)(can_ctrl_t * p_ctrl); fsp_err_t (*modeTransition)(can_ctrl_t * p_ctrl, can_operation_mode_t operation_mode, can_test_mode_t test_mode); fsp_err_t (*infoGet)(can_ctrl_t * p_ctrl, can_info_t * p_info); fsp_err_t (*callbackSet)(can_ctrl_t * p_ctrl, void (*p_callback)(can_callback_args_t *), void * p_context, can_callback_args_t * p_callback_memory); } can_api_t;
typedef struct st_can_instance { can_ctrl_t * p_ctrl; const can_cfg_t * p_cfg; const can_api_t * p_api; } can_instance_t;
typedef enum e_can_status
{
    CAN_STATUS_NEW_DATA = 1,
    CAN_STATUS_SENT_DATA = 2,
    CAN_STATUS_RECEIVE_FIFO = 4,
    CAN_STATUS_TRANSMIT_FIFO = 8,
    CAN_STATUS_NORMAL_MBOX_MESSAGE_LOST = 16,
    CAN_STATUS_FIFO_MBOX_MESSAGE_LOST = 32,
    CAN_STATUS_TRANSMISSION_ABORT = 64,
    CAN_STATUS_ERROR = 128,
    CAN_STATUS_RESET_MODE = 256,
    CAN_STATUS_HALT_MODE = 512,
    CAN_STATUS_SLEEP_MODE = 1024,
    CAN_STATUS_ERROR_PASSIVE = 2048,
    CAN_STATUS_BUS_OFF = 4096,
} can_status_t;
typedef enum e_can_error
{
    CAN_ERROR_STUFF = 1,
    CAN_ERROR_FORM = 2,
    CAN_ERROR_ACK = 4,
    CAN_ERROR_CRC = 8,
    CAN_ERROR_BIT_RECESSIVE = 16,
    CAN_ERROR_BIT_DOMINANT = 32,
    CAN_ERROR_ACK_DELIMITER = 64,
} can_error_t;
typedef enum e_can_mailbox_id
{
    CAN_MAILBOX_ID_0 = 0,
    CAN_MAILBOX_ID_1 = 1,
    CAN_MAILBOX_ID_2 = 2,
    CAN_MAILBOX_ID_3 = 3,
    CAN_MAILBOX_ID_4 = 4,
    CAN_MAILBOX_ID_5 = 5,
    CAN_MAILBOX_ID_6 = 6,
    CAN_MAILBOX_ID_7 = 7,
    CAN_MAILBOX_ID_8 = 8,
    CAN_MAILBOX_ID_9 = 9,
    CAN_MAILBOX_ID_10 = 10,
    CAN_MAILBOX_ID_11 = 11,
    CAN_MAILBOX_ID_12 = 12,
    CAN_MAILBOX_ID_13 = 13,
    CAN_MAILBOX_ID_14 = 14,
    CAN_MAILBOX_ID_15 = 15,
    CAN_MAILBOX_ID_16 = 16,
    CAN_MAILBOX_ID_17 = 17,
    CAN_MAILBOX_ID_18 = 18,
    CAN_MAILBOX_ID_19 = 19,
    CAN_MAILBOX_ID_20 = 20,
    CAN_MAILBOX_ID_21 = 21,
    CAN_MAILBOX_ID_22 = 22,
    CAN_MAILBOX_ID_23 = 23,
    CAN_MAILBOX_ID_24 = 24,
    CAN_MAILBOX_ID_25 = 25,
    CAN_MAILBOX_ID_26 = 26,
    CAN_MAILBOX_ID_27 = 27,
    CAN_MAILBOX_ID_28 = 28,
    CAN_MAILBOX_ID_29 = 29,
    CAN_MAILBOX_ID_30 = 30,
    CAN_MAILBOX_ID_31 = 31,
    CAN_MAILBOX_ID_TX_FIFO = 24,
    CAN_MAILBOX_ID_RX_FIFO = 28,
} can_mailbox_number_t;
typedef enum e_can_mailbox_send_receive
{
    CAN_MAILBOX_RECEIVE = 0,
    CAN_MAILBOX_TRANSMIT = 1,
} can_mailbox_send_receive_t;
typedef enum e_can_global_id_mode
{
    CAN_GLOBAL_ID_MODE_STANDARD = 0,
    CAN_GLOBAL_ID_MODE_EXTENDED = 1,
    CAN_GLOBAL_ID_MODE_MIXED = 2,
} can_global_id_mode_t;
typedef enum e_can_message_mode
{
    CAN_MESSAGE_MODE_OVERWRITE = 0,
    CAN_MESSAGE_MODE_OVERRUN = 1,
} can_message_mode_t;
typedef enum e_can_clock_source
{
    CAN_CLOCK_SOURCE_PCLKB = 0,
    CAN_CLOCK_SOURCE_CANMCLK = 1,
} can_clock_source_t;
typedef enum e_can_fifo_interrupt_mode
{
    CAN_FIFO_INTERRUPT_MODE_TX_EVERY_FRAME = 0x01000000,
    CAN_FIFO_INTERRUPT_MODE_RX_EVERY_FRAME = 0x10000000,
    CAN_FIFO_INTERRUPT_MODE_TX_EMPTY = 0x03000000,
} can_fifo_interrupt_mode_t;
typedef struct st_can_mailbox { uint32_t mailbox_id; can_id_mode_t id_mode; can_frame_type_t frame_type; can_mailbox_send_receive_t mailbox_type; } can_mailbox_t;
typedef struct st_can_fifo_interrupt_cfg { can_fifo_interrupt_mode_t fifo_int_mode; IRQn_Type tx_fifo_irq; IRQn_Type rx_fifo_irq; } can_fifo_interrupt_cfg_t;
typedef struct st_can_rx_fifo_cfg { uint32_t rx_fifo_mask1; uint32_t rx_fifo_mask2; can_mailbox_t rx_fifo_id1; can_mailbox_t rx_fifo_id2; } can_rx_fifo_cfg_t;
typedef struct st_can_extended_cfg { can_clock_source_t clock_source; uint32_t * p_mailbox_mask; can_mailbox_t * p_mailbox; can_global_id_mode_t global_id_mode; uint32_t mailbox_count; can_message_mode_t message_mode; const can_fifo_interrupt_cfg_t * p_fifo_int_cfg; can_rx_fifo_cfg_t * p_rx_fifo_cfg; } can_extended_cfg_t;
typedef struct st_can_instance_ctrl { const can_cfg_t * p_cfg; void * p_reg; uint32_t open; can_operation_mode_t operation_mode; can_test_mode_t test_mode; can_id_mode_t id_mode; uint32_t mailbox_count; can_mailbox_t * p_mailbox; can_clock_source_t clock_source; void (*p_callback)(can_callback_args_t *); can_callback_args_t * p_callback_memory; void * p_context; } can_instance_ctrl_t;