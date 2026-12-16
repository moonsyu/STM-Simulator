typedef int IRQn_Type;
typedef enum e_fsp_err
{
    FSP_SUCCESS = 0,
    FSP_ERR_ASSERTION = 1,
    FSP_ERR_INVALID_POINTER = 2,
    FSP_ERR_INVALID_ARGUMENT = 3,
    FSP_ERR_INVALID_CHANNEL = 4,
    FSP_ERR_INVALID_MODE = 5,
    FSP_ERR_UNSUPPORTED = 6,
    FSP_ERR_NOT_OPEN = 7,
    FSP_ERR_IN_USE = 8,
    FSP_ERR_OUT_OF_MEMORY = 9,
    FSP_ERR_HW_LOCKED = 10,
    FSP_ERR_IRQ_BSP_DISABLED = 11,
    FSP_ERR_OVERFLOW = 12,
    FSP_ERR_UNDERFLOW = 13,
    FSP_ERR_ALREADY_OPEN = 14,
    FSP_ERR_APPROXIMATION = 15,
    FSP_ERR_CLAMPED = 16,
    FSP_ERR_INVALID_RATE = 17,
    FSP_ERR_ABORTED = 18,
    FSP_ERR_NOT_ENABLED = 19,
    FSP_ERR_TIMEOUT = 20,
    FSP_ERR_INVALID_BLOCKS = 21,
    FSP_ERR_INVALID_ADDRESS = 22,
    FSP_ERR_INVALID_SIZE = 23,
    FSP_ERR_WRITE_FAILED = 24,
    FSP_ERR_ERASE_FAILED = 25,
    FSP_ERR_INVALID_CALL = 26,
    FSP_ERR_INVALID_HW_CONDITION = 27,
    FSP_ERR_INVALID_FACTORY_FLASH = 28,
    FSP_ERR_INVALID_STATE = 30,
    FSP_ERR_NOT_ERASED = 31,
    FSP_ERR_PE_FAILURE = 500,
    FSP_ERR_CMD_LOCKED = 501,
    FSP_ERR_FCLK = 502,
    FSP_ERR_INVALID_LINKED_ADDRESS = 503,
    FSP_ERR_BLANK_CHECK_FAILED = 504,
} fsp_err_t;
typedef enum e_bsp_io_level
{
    BSP_IO_LEVEL_LOW = 0,
    BSP_IO_LEVEL_HIGH = 1,
} bsp_io_level_t;
typedef enum e_bsp_io_dir
{
    BSP_IO_DIRECTION_INPUT = 0,
    BSP_IO_DIRECTION_OUTPUT = 1,
} bsp_io_direction_t;
typedef enum e_bsp_io_port
{
    BSP_IO_PORT_00 = 0x0000,
    BSP_IO_PORT_01 = 0x0100,
    BSP_IO_PORT_02 = 0x0200,
    BSP_IO_PORT_03 = 0x0300,
    BSP_IO_PORT_04 = 0x0400,
    BSP_IO_PORT_05 = 0x0500,
    BSP_IO_PORT_06 = 0x0600,
    BSP_IO_PORT_07 = 0x0700,
    BSP_IO_PORT_08 = 0x0800,
    BSP_IO_PORT_09 = 0x0900,
} bsp_io_port_t;
typedef enum e_bsp_io_port_pin_t
{
    BSP_IO_PORT_00_PIN_00 = 0x0000,
    BSP_IO_PORT_00_PIN_01 = 0x0001,
    BSP_IO_PORT_00_PIN_02 = 0x0002,
    BSP_IO_PORT_00_PIN_03 = 0x0003,
    BSP_IO_PORT_00_PIN_04 = 0x0004,
    BSP_IO_PORT_00_PIN_05 = 0x0005,
    BSP_IO_PORT_00_PIN_06 = 0x0006,
    BSP_IO_PORT_00_PIN_07 = 0x0007,
    BSP_IO_PORT_00_PIN_08 = 0x0008,
    BSP_IO_PORT_00_PIN_09 = 0x0009,
    BSP_IO_PORT_00_PIN_10 = 0x000A,
    BSP_IO_PORT_00_PIN_11 = 0x000B,
    BSP_IO_PORT_00_PIN_12 = 0x000C,
    BSP_IO_PORT_00_PIN_13 = 0x000D,
    BSP_IO_PORT_00_PIN_14 = 0x000E,
    BSP_IO_PORT_00_PIN_15 = 0x000F,
    BSP_IO_PORT_01_PIN_00 = 0x0100,
    BSP_IO_PORT_01_PIN_01 = 0x0101,
    BSP_IO_PORT_01_PIN_02 = 0x0102,
    BSP_IO_PORT_01_PIN_03 = 0x0103,
    BSP_IO_PORT_01_PIN_04 = 0x0104,
    BSP_IO_PORT_01_PIN_05 = 0x0105,
    BSP_IO_PORT_01_PIN_06 = 0x0106,
    BSP_IO_PORT_01_PIN_07 = 0x0107,
    BSP_IO_PORT_01_PIN_08 = 0x0108,
    BSP_IO_PORT_01_PIN_09 = 0x0109,
    BSP_IO_PORT_01_PIN_10 = 0x010A,
    BSP_IO_PORT_01_PIN_11 = 0x010B,
    BSP_IO_PORT_01_PIN_12 = 0x010C,
    BSP_IO_PORT_01_PIN_13 = 0x010D,
    BSP_IO_PORT_01_PIN_14 = 0x010E,
    BSP_IO_PORT_01_PIN_15 = 0x010F,
    BSP_IO_PORT_02_PIN_00 = 0x0200,
    BSP_IO_PORT_02_PIN_01 = 0x0201,
    BSP_IO_PORT_02_PIN_02 = 0x0202,
    BSP_IO_PORT_02_PIN_03 = 0x0203,
    BSP_IO_PORT_02_PIN_04 = 0x0204,
    BSP_IO_PORT_02_PIN_05 = 0x0205,
    BSP_IO_PORT_02_PIN_06 = 0x0206,
    BSP_IO_PORT_02_PIN_07 = 0x0207,
    BSP_IO_PORT_02_PIN_08 = 0x0208,
    BSP_IO_PORT_02_PIN_09 = 0x0209,
    BSP_IO_PORT_02_PIN_10 = 0x020A,
    BSP_IO_PORT_02_PIN_11 = 0x020B,
    BSP_IO_PORT_02_PIN_12 = 0x020C,
    BSP_IO_PORT_02_PIN_13 = 0x020D,
    BSP_IO_PORT_02_PIN_14 = 0x020E,
    BSP_IO_PORT_02_PIN_15 = 0x020F,
    BSP_IO_PORT_03_PIN_00 = 0x0300,
    BSP_IO_PORT_03_PIN_01 = 0x0301,
    BSP_IO_PORT_03_PIN_02 = 0x0302,
    BSP_IO_PORT_03_PIN_03 = 0x0303,
    BSP_IO_PORT_03_PIN_04 = 0x0304,
    BSP_IO_PORT_03_PIN_05 = 0x0305,
    BSP_IO_PORT_03_PIN_06 = 0x0306,
    BSP_IO_PORT_03_PIN_07 = 0x0307,
    BSP_IO_PORT_03_PIN_08 = 0x0308,
    BSP_IO_PORT_03_PIN_09 = 0x0309,
    BSP_IO_PORT_03_PIN_10 = 0x030A,
    BSP_IO_PORT_03_PIN_11 = 0x030B,
    BSP_IO_PORT_03_PIN_12 = 0x030C,
    BSP_IO_PORT_03_PIN_13 = 0x030D,
    BSP_IO_PORT_03_PIN_14 = 0x030E,
    BSP_IO_PORT_03_PIN_15 = 0x030F,
    BSP_IO_PORT_04_PIN_00 = 0x0400,
    BSP_IO_PORT_04_PIN_01 = 0x0401,
    BSP_IO_PORT_04_PIN_02 = 0x0402,
    BSP_IO_PORT_04_PIN_03 = 0x0403,
    BSP_IO_PORT_04_PIN_04 = 0x0404,
    BSP_IO_PORT_04_PIN_05 = 0x0405,
    BSP_IO_PORT_04_PIN_06 = 0x0406,
    BSP_IO_PORT_04_PIN_07 = 0x0407,
    BSP_IO_PORT_04_PIN_08 = 0x0408,
    BSP_IO_PORT_04_PIN_09 = 0x0409,
    BSP_IO_PORT_04_PIN_10 = 0x040A,
    BSP_IO_PORT_04_PIN_11 = 0x040B,
    BSP_IO_PORT_04_PIN_12 = 0x040C,
    BSP_IO_PORT_04_PIN_13 = 0x040D,
    BSP_IO_PORT_04_PIN_14 = 0x040E,
    BSP_IO_PORT_04_PIN_15 = 0x040F,
    BSP_IO_PORT_05_PIN_00 = 0x0500,
    BSP_IO_PORT_05_PIN_01 = 0x0501,
    BSP_IO_PORT_05_PIN_02 = 0x0502,
    BSP_IO_PORT_05_PIN_03 = 0x0503,
    BSP_IO_PORT_05_PIN_04 = 0x0504,
    BSP_IO_PORT_05_PIN_05 = 0x0505,
    BSP_IO_PORT_05_PIN_06 = 0x0506,
    BSP_IO_PORT_05_PIN_07 = 0x0507,
    BSP_IO_PORT_05_PIN_08 = 0x0508,
    BSP_IO_PORT_05_PIN_09 = 0x0509,
    BSP_IO_PORT_05_PIN_10 = 0x050A,
    BSP_IO_PORT_05_PIN_11 = 0x050B,
    BSP_IO_PORT_05_PIN_12 = 0x050C,
    BSP_IO_PORT_05_PIN_13 = 0x050D,
    BSP_IO_PORT_05_PIN_14 = 0x050E,
    BSP_IO_PORT_05_PIN_15 = 0x050F,
    BSP_IO_PORT_06_PIN_00 = 0x0600,
    BSP_IO_PORT_06_PIN_01 = 0x0601,
    BSP_IO_PORT_06_PIN_02 = 0x0602,
    BSP_IO_PORT_06_PIN_03 = 0x0603,
    BSP_IO_PORT_06_PIN_04 = 0x0604,
    BSP_IO_PORT_06_PIN_05 = 0x0605,
    BSP_IO_PORT_06_PIN_06 = 0x0606,
    BSP_IO_PORT_06_PIN_07 = 0x0607,
    BSP_IO_PORT_06_PIN_08 = 0x0608,
    BSP_IO_PORT_06_PIN_09 = 0x0609,
    BSP_IO_PORT_06_PIN_10 = 0x060A,
    BSP_IO_PORT_06_PIN_11 = 0x060B,
    BSP_IO_PORT_06_PIN_12 = 0x060C,
    BSP_IO_PORT_06_PIN_13 = 0x060D,
    BSP_IO_PORT_06_PIN_14 = 0x060E,
    BSP_IO_PORT_06_PIN_15 = 0x060F,
    BSP_IO_PORT_07_PIN_00 = 0x0700,
    BSP_IO_PORT_07_PIN_01 = 0x0701,
    BSP_IO_PORT_07_PIN_02 = 0x0702,
    BSP_IO_PORT_07_PIN_03 = 0x0703,
    BSP_IO_PORT_07_PIN_04 = 0x0704,
    BSP_IO_PORT_07_PIN_05 = 0x0705,
    BSP_IO_PORT_07_PIN_06 = 0x0706,
    BSP_IO_PORT_07_PIN_07 = 0x0707,
    BSP_IO_PORT_07_PIN_08 = 0x0708,
    BSP_IO_PORT_07_PIN_09 = 0x0709,
    BSP_IO_PORT_07_PIN_10 = 0x070A,
    BSP_IO_PORT_07_PIN_11 = 0x070B,
    BSP_IO_PORT_07_PIN_12 = 0x070C,
    BSP_IO_PORT_07_PIN_13 = 0x070D,
    BSP_IO_PORT_07_PIN_14 = 0x070E,
    BSP_IO_PORT_07_PIN_15 = 0x070F,
    BSP_IO_PORT_08_PIN_00 = 0x0800,
    BSP_IO_PORT_08_PIN_01 = 0x0801,
    BSP_IO_PORT_08_PIN_02 = 0x0802,
    BSP_IO_PORT_08_PIN_03 = 0x0803,
    BSP_IO_PORT_08_PIN_04 = 0x0804,
    BSP_IO_PORT_08_PIN_05 = 0x0805,
    BSP_IO_PORT_08_PIN_06 = 0x0806,
    BSP_IO_PORT_08_PIN_07 = 0x0807,
    BSP_IO_PORT_08_PIN_08 = 0x0808,
    BSP_IO_PORT_08_PIN_09 = 0x0809,
    BSP_IO_PORT_08_PIN_10 = 0x080A,
    BSP_IO_PORT_08_PIN_11 = 0x080B,
    BSP_IO_PORT_08_PIN_12 = 0x080C,
    BSP_IO_PORT_08_PIN_13 = 0x080D,
    BSP_IO_PORT_08_PIN_14 = 0x080E,
    BSP_IO_PORT_08_PIN_15 = 0x080F,
    BSP_IO_PORT_09_PIN_00 = 0x0900,
    BSP_IO_PORT_09_PIN_01 = 0x0901,
    BSP_IO_PORT_09_PIN_02 = 0x0902,
    BSP_IO_PORT_09_PIN_03 = 0x0903,
    BSP_IO_PORT_09_PIN_04 = 0x0904,
    BSP_IO_PORT_09_PIN_05 = 0x0905,
    BSP_IO_PORT_09_PIN_06 = 0x0906,
    BSP_IO_PORT_09_PIN_07 = 0x0907,
    BSP_IO_PORT_09_PIN_08 = 0x0908,
    BSP_IO_PORT_09_PIN_09 = 0x0909,
    BSP_IO_PORT_09_PIN_10 = 0x090A,
    BSP_IO_PORT_09_PIN_11 = 0x090B,
    BSP_IO_PORT_09_PIN_12 = 0x090C,
    BSP_IO_PORT_09_PIN_13 = 0x090D,
    BSP_IO_PORT_09_PIN_14 = 0x090E,
    BSP_IO_PORT_09_PIN_15 = 0x090F,
} bsp_io_port_pin_t;
typedef enum e_bsp_delay_units
{
    BSP_DELAY_UNITS_SECONDS = 1000000,
    BSP_DELAY_UNITS_MILLISECONDS = 1000,
    BSP_DELAY_UNITS_MICROSECONDS = 1,
} bsp_delay_units_t;
typedef enum e_bsp_warm_start_event
{
    BSP_WARM_START_RESET = 0,
    BSP_WARM_START_POST_CLOCK = 1,
    BSP_WARM_START_POST_C = 2,
} bsp_warm_start_event_t;
typedef enum e_ioport_cfg_options
{
    IOPORT_CFG_PORT_DIRECTION_INPUT = 0,
    IOPORT_CFG_PORT_DIRECTION_OUTPUT = 4,
    IOPORT_CFG_PORT_OUTPUT_LOW = 0,
    IOPORT_CFG_PORT_OUTPUT_HIGH = 1,
    IOPORT_CFG_PULLUP_ENABLE = 0x10,
    IOPORT_CFG_PIM_TTL = 0x20,
    IOPORT_CFG_NMOS_ENABLE = 0x40,
    IOPORT_CFG_PMOS_ENABLE = 0x80,
    IOPORT_CFG_DRIVE_MID = 0x400,
    IOPORT_CFG_DRIVE_HS_HIGH = 0x800,
    IOPORT_CFG_DRIVE_MID_IIC = 0x800,
    IOPORT_CFG_DRIVE_HIGH = 0xC00,
    IOPORT_CFG_EVENT_RISING_EDGE = 0x1000,
    IOPORT_CFG_EVENT_FALLING_EDGE = 0x2000,
    IOPORT_CFG_EVENT_BOTH_EDGES = 0x3000,
    IOPORT_CFG_IRQ_ENABLE = 0x4000,
    IOPORT_CFG_ANALOG_ENABLE = 0x8000,
    IOPORT_CFG_PERIPHERAL_PIN = 0x10000,
} ioport_cfg_options_t;
typedef enum e_ioport_peripheral
{
    IOPORT_PERIPHERAL_DEBUG = 0x00000000,
    IOPORT_PERIPHERAL_AGT = 0x01000000,
    IOPORT_PERIPHERAL_GPT0 = 0x02000000,
    IOPORT_PERIPHERAL_GPT1 = 0x03000000,
    IOPORT_PERIPHERAL_SCI0_2_4_6_8 = 0x04000000,
    IOPORT_PERIPHERAL_SCI1_3_5_7_9 = 0x05000000,
    IOPORT_PERIPHERAL_SPI = 0x06000000,
    IOPORT_PERIPHERAL_IIC = 0x07000000,
    IOPORT_PERIPHERAL_CLKOUT_COMP_RTC = 0x09000000,
    IOPORT_PERIPHERAL_CAC_AD = 0x0A000000,
    IOPORT_PERIPHERAL_IO = 0,
} ioport_peripheral_t;
typedef enum e_external_irq_trigger
{
    EXTERNAL_IRQ_TRIGGER_FALLING = 0,
    EXTERNAL_IRQ_TRIGGER_RISING = 1,
    EXTERNAL_IRQ_TRIGGER_BOTH_EDGE = 2,
    EXTERNAL_IRQ_TRIGGER_LEVEL_LOW = 3,
    EXTERNAL_IRQ_TRIGGER_LEVEL_HIGH = 4,
} external_irq_trigger_t;
typedef enum e_external_irq_clock_source_div
{
    EXTERNAL_IRQ_CLOCK_SOURCE_DIV_1 = 0,
    EXTERNAL_IRQ_CLOCK_SOURCE_DIV_8 = 1,
    EXTERNAL_IRQ_CLOCK_SOURCE_DIV_32 = 2,
    EXTERNAL_IRQ_CLOCK_SOURCE_DIV_64 = 3,
} external_irq_clock_source_div_t;
typedef enum e_uart_event
{
    UART_EVENT_RX_COMPLETE = 1,
    UART_EVENT_TX_COMPLETE = 2,
    UART_EVENT_RX_CHAR = 4,
    UART_EVENT_ERR_PARITY = 8,
    UART_EVENT_ERR_FRAMING = 16,
    UART_EVENT_ERR_OVERFLOW = 32,
    UART_EVENT_BREAK_DETECT = 64,
    UART_EVENT_TX_DATA_EMPTY = 128,
} uart_event_t;
typedef enum e_uart_data_bits
{
    UART_DATA_BITS_9 = 0,
    UART_DATA_BITS_8 = 2,
    UART_DATA_BITS_7 = 3,
} uart_data_bits_t;
typedef enum e_uart_parity
{
    UART_PARITY_OFF = 0,
    UART_PARITY_ZERO = 1,
    UART_PARITY_EVEN = 2,
    UART_PARITY_ODD = 3,
} uart_parity_t;
typedef enum e_uart_stop_bits
{
    UART_STOP_BITS_1 = 0,
    UART_STOP_BITS_2 = 1,
} uart_stop_bits_t;
typedef enum e_uart_dir
{
    UART_DIR_RX = 1,
    UART_DIR_TX = 2,
    UART_DIR_RX_TX = 3,
} uart_dir_t;
typedef enum e_timer_event
{
    TIMER_EVENT_CYCLE_END = 0,
    TIMER_EVENT_CREST = 0,
    TIMER_EVENT_CAPTURE_A = 1,
    TIMER_EVENT_CAPTURE_B = 2,
    TIMER_EVENT_TROUGH = 3,
    TIMER_EVENT_COMPARE_A = 4,
    TIMER_EVENT_COMPARE_B = 5,
    TIMER_EVENT_COMPARE_C = 6,
    TIMER_EVENT_COMPARE_D = 7,
    TIMER_EVENT_COMPARE_E = 8,
    TIMER_EVENT_COMPARE_F = 9,
    TIMER_EVENT_DEAD_TIME = 10,
} timer_event_t;
typedef enum e_timer_mode
{
    TIMER_MODE_PERIODIC = 0,
    TIMER_MODE_ONE_SHOT = 1,
    TIMER_MODE_PWM = 2,
    TIMER_MODE_ONE_SHOT_PULSE = 3,
    TIMER_MODE_TRIANGLE_WAVE_SYMMETRIC_PWM = 4,
    TIMER_MODE_TRIANGLE_WAVE_ASYMMETRIC_PWM = 5,
} timer_mode_t;
typedef enum e_timer_direction
{
    TIMER_DIRECTION_DOWN = 0,
    TIMER_DIRECTION_UP = 1,
} timer_direction_t;
typedef enum e_timer_state
{
    TIMER_STATE_STOPPED = 0,
    TIMER_STATE_COUNTING = 1,
    TIMER_STATE_UNKNOWN = 2,
} timer_state_t;
typedef enum e_timer_source_div
{
    TIMER_SOURCE_DIV_1 = 0,
    TIMER_SOURCE_DIV_2 = 1,
    TIMER_SOURCE_DIV_4 = 2,
    TIMER_SOURCE_DIV_8 = 3,
    TIMER_SOURCE_DIV_16 = 4,
    TIMER_SOURCE_DIV_32 = 5,
    TIMER_SOURCE_DIV_64 = 6,
    TIMER_SOURCE_DIV_128 = 7,
    TIMER_SOURCE_DIV_256 = 8,
    TIMER_SOURCE_DIV_512 = 9,
    TIMER_SOURCE_DIV_1024 = 10,
} timer_source_div_t;
typedef enum e_gpt_io_pin
{
    GPT_IO_PIN_GTIOCA = 0,
    GPT_IO_PIN_GTIOCB = 1,
    GPT_IO_PIN_GTIOCA_AND_GTIOCB = 2,
} gpt_io_pin_t;
typedef enum e_gpt_pin_level
{
    GPT_PIN_LEVEL_LOW = 0,
    GPT_PIN_LEVEL_HIGH = 1,
} gpt_pin_level_t;
typedef enum e_agt_clock
{
    AGT_CLOCK_PCLKB = 0x00,
    AGT_CLOCK_LOCO = 0x40,
    AGT_CLOCK_AGT_UNDERFLOW = 0x50,
    AGT_CLOCK_SUBCLOCK = 0x60,
} agt_clock_t;
typedef enum e_adc_mode
{
    ADC_MODE_SINGLE_SCAN = 0,
    ADC_MODE_GROUP_SCAN = 1,
    ADC_MODE_CONTINUOUS_SCAN = 2,
} adc_mode_t;
typedef enum e_adc_resolution
{
    ADC_RESOLUTION_12_BIT = 0,
    ADC_RESOLUTION_10_BIT = 1,
    ADC_RESOLUTION_8_BIT = 2,
    ADC_RESOLUTION_14_BIT = 3,
} adc_resolution_t;
typedef enum e_adc_alignment
{
    ADC_ALIGNMENT_RIGHT = 0,
    ADC_ALIGNMENT_LEFT = 1,
} adc_alignment_t;
typedef enum e_adc_trigger
{
    ADC_TRIGGER_SOFTWARE = 0,
    ADC_TRIGGER_SYNC_ELC = 2,
    ADC_TRIGGER_ASYNC_EXTERNAL = 3,
} adc_trigger_t;
typedef enum e_adc_event
{
    ADC_EVENT_SCAN_COMPLETE = 0,
    ADC_EVENT_SCAN_COMPLETE_GROUP_B = 1,
    ADC_EVENT_SCAN_COMPLETE_GROUP_C = 2,
    ADC_EVENT_CALIBRATION_COMPLETE = 3,
    ADC_EVENT_CONVERSION_COMPLETE = 4,
    ADC_EVENT_CALIBRATION_REQUEST = 5,
    ADC_EVENT_CONVERSION_ERROR = 6,
    ADC_EVENT_OVERFLOW = 7,
    ADC_EVENT_LIMIT_CLIP = 8,
    ADC_EVENT_FIFO_READ_REQUEST = 9,
    ADC_EVENT_FIFO_OVERFLOW = 10,
} adc_event_t;
typedef enum e_adc_state
{
    ADC_STATE_IDLE = 0,
    ADC_STATE_SCAN_IN_PROGRESS = 1,
    ADC_STATE_CALIBRATION_IN_PROGRESS = 2,
} adc_state_t;
typedef enum e_adc_channel
{
    ADC_CHANNEL_0 = 0,
    ADC_CHANNEL_1 = 1,
    ADC_CHANNEL_2 = 2,
    ADC_CHANNEL_3 = 3,
    ADC_CHANNEL_4 = 4,
    ADC_CHANNEL_5 = 5,
    ADC_CHANNEL_6 = 6,
    ADC_CHANNEL_7 = 7,
    ADC_CHANNEL_8 = 8,
    ADC_CHANNEL_9 = 9,
    ADC_CHANNEL_10 = 10,
    ADC_CHANNEL_11 = 11,
    ADC_CHANNEL_12 = 12,
    ADC_CHANNEL_13 = 13,
    ADC_CHANNEL_14 = 14,
    ADC_CHANNEL_15 = 15,
    ADC_CHANNEL_16 = 16,
    ADC_CHANNEL_17 = 17,
    ADC_CHANNEL_18 = 18,
    ADC_CHANNEL_19 = 19,
    ADC_CHANNEL_20 = 20,
    ADC_CHANNEL_21 = 21,
    ADC_CHANNEL_22 = 22,
    ADC_CHANNEL_23 = 23,
    ADC_CHANNEL_24 = 24,
    ADC_CHANNEL_25 = 25,
    ADC_CHANNEL_26 = 26,
    ADC_CHANNEL_27 = 27,
    ADC_CHANNEL_28 = 28,
    ADC_CHANNEL_TEMPERATURE = -3,
    ADC_CHANNEL_VOLT = -2,
} adc_channel_t;
typedef enum e_adc_mask
{
    ADC_MASK_CHANNEL_0 = 0x00000001,
    ADC_MASK_CHANNEL_1 = 0x00000002,
    ADC_MASK_CHANNEL_2 = 0x00000004,
    ADC_MASK_CHANNEL_3 = 0x00000008,
    ADC_MASK_CHANNEL_4 = 0x00000010,
    ADC_MASK_CHANNEL_5 = 0x00000020,
    ADC_MASK_CHANNEL_6 = 0x00000040,
    ADC_MASK_CHANNEL_7 = 0x00000080,
    ADC_MASK_CHANNEL_8 = 0x00000100,
    ADC_MASK_CHANNEL_9 = 0x00000200,
    ADC_MASK_CHANNEL_10 = 0x00000400,
    ADC_MASK_CHANNEL_11 = 0x00000800,
    ADC_MASK_CHANNEL_12 = 0x00001000,
    ADC_MASK_CHANNEL_13 = 0x00002000,
    ADC_MASK_CHANNEL_14 = 0x00004000,
    ADC_MASK_CHANNEL_15 = 0x00008000,
    ADC_MASK_CHANNEL_16 = 0x00010000,
    ADC_MASK_CHANNEL_17 = 0x00020000,
    ADC_MASK_CHANNEL_18 = 0x00040000,
    ADC_MASK_CHANNEL_19 = 0x00080000,
    ADC_MASK_CHANNEL_20 = 0x00100000,
    ADC_MASK_CHANNEL_21 = 0x00200000,
    ADC_MASK_CHANNEL_22 = 0x00400000,
    ADC_MASK_CHANNEL_23 = 0x00800000,
    ADC_MASK_CHANNEL_24 = 0x01000000,
    ADC_MASK_CHANNEL_25 = 0x02000000,
    ADC_MASK_CHANNEL_26 = 0x04000000,
    ADC_MASK_CHANNEL_27 = 0x08000000,
    ADC_MASK_CHANNEL_28 = 0x10000000,
} adc_mask_t;
typedef enum e_i2c_master_rate
{
    I2C_MASTER_RATE_STANDARD = 100000,
    I2C_MASTER_RATE_FAST = 400000,
    I2C_MASTER_RATE_FASTPLUS = 1000000,
} i2c_master_rate_t;
typedef enum e_i2c_master_addr_mode
{
    I2C_MASTER_ADDR_MODE_7BIT = 1,
    I2C_MASTER_ADDR_MODE_10BIT = 2,
} i2c_master_addr_mode_t;
typedef enum e_i2c_master_event
{
    I2C_MASTER_EVENT_ABORTED = 1,
    I2C_MASTER_EVENT_RX_COMPLETE = 2,
    I2C_MASTER_EVENT_TX_COMPLETE = 3,
    I2C_MASTER_EVENT_START = 4,
    I2C_MASTER_EVENT_BYTE_ACK = 5,
} i2c_master_event_t;
typedef struct st_ioport_instance_ctrl { uint32_t open; } ioport_instance_ctrl_t;
typedef struct st_ioport_pin_cfg { uint32_t pin_cfg; bsp_io_port_pin_t pin; } ioport_pin_cfg_t;
typedef struct st_ioport_cfg { uint16_t number_of_pins; const ioport_pin_cfg_t * p_pin_cfg_data; void * p_extend; } ioport_cfg_t;
typedef struct st_ioport_instance { ioport_instance_ctrl_t * p_ctrl; const ioport_cfg_t * p_cfg; void * p_api; } ioport_instance_t;
typedef struct st_icu_instance_ctrl { uint32_t open; } icu_instance_ctrl_t;
typedef struct st_external_irq_cfg { uint8_t channel; uint8_t ipl; IRQn_Type irq; external_irq_trigger_t trigger; bool filter_enable; external_irq_clock_source_div_t clock_source_div; void * p_context; void * p_extend; } external_irq_cfg_t;
typedef struct st_external_irq_instance { icu_instance_ctrl_t * p_ctrl; const external_irq_cfg_t * p_cfg; void * p_api; } external_irq_instance_t;
typedef struct st_external_irq_callback_args { void * p_context; uint32_t channel; } external_irq_callback_args_t;
typedef struct st_sci_uart_instance_ctrl { uint32_t open; } sci_uart_instance_ctrl_t;
typedef struct st_sci_uart_extended_cfg { uint32_t clock; uint32_t rx_edge_start; uint32_t noise_cancel; uint32_t rx_fifo_trigger; uint32_t flow_control; } sci_uart_extended_cfg_t;
typedef struct st_uart_cfg { uint8_t channel; uart_data_bits_t data_bits; uart_parity_t parity; uart_stop_bits_t stop_bits; void * p_context; const sci_uart_extended_cfg_t * p_extend; uint8_t rxi_ipl; uint8_t txi_ipl; uint8_t tei_ipl; uint8_t eri_ipl; IRQn_Type rxi_irq; IRQn_Type txi_irq; IRQn_Type tei_irq; IRQn_Type eri_irq; } uart_cfg_t;
typedef struct st_uart_instance { sci_uart_instance_ctrl_t * p_ctrl; const uart_cfg_t * p_cfg; void * p_api; } uart_instance_t;
typedef struct st_uart_callback_arg { uint32_t channel; uart_event_t event; uint32_t data; void * p_context; } uart_callback_args_t;
typedef struct st_uart_info { uint32_t write_bytes_max; uint32_t read_bytes_max; } uart_info_t;
typedef struct st_gpt_instance_ctrl { uint32_t open; } gpt_instance_ctrl_t;
typedef struct st_agt_instance_ctrl { uint32_t open; } agt_instance_ctrl_t;
typedef struct st_timer_cfg { timer_mode_t mode; uint32_t period_counts; timer_source_div_t source_div; uint32_t duty_cycle_counts; uint8_t channel; uint8_t cycle_end_ipl; IRQn_Type cycle_end_irq; void * p_context; void * p_extend; } timer_cfg_t;
typedef struct st_timer_instance { void * p_ctrl; const timer_cfg_t * p_cfg; void * p_api; } timer_instance_t;
typedef struct st_timer_callback_args { timer_event_t event; uint32_t capture; void * p_context; } timer_callback_args_t;
typedef struct st_timer_info { timer_direction_t count_direction; uint32_t clock_frequency; uint32_t period_counts; } timer_info_t;
typedef struct st_timer_status { uint32_t counter; timer_state_t state; } timer_status_t;
typedef struct st_adc_instance_ctrl { uint32_t open; } adc_instance_ctrl_t;
typedef struct st_adc_cfg { uint16_t unit; adc_mode_t mode; adc_resolution_t resolution; adc_alignment_t alignment; adc_trigger_t trigger; IRQn_Type scan_end_irq; uint8_t scan_end_ipl; void * p_context; void * p_extend; } adc_cfg_t;
typedef struct st_adc_channel_cfg { uint32_t scan_mask; uint32_t scan_mask_group_b; uint32_t add_mask; uint32_t sample_hold_mask; uint8_t sample_hold_states; } adc_channel_cfg_t;
typedef struct st_adc_instance { adc_instance_ctrl_t * p_ctrl; const adc_cfg_t * p_cfg; const adc_channel_cfg_t * p_channel_cfg; void * p_api; } adc_instance_t;
typedef struct st_adc_status { adc_state_t state; } adc_status_t;
typedef struct st_adc_callback_args { uint16_t unit; adc_event_t event; void * p_context; adc_channel_t channel; uint32_t group_mask; } adc_callback_args_t;
typedef struct st_iic_master_instance_ctrl { uint32_t open; } iic_master_instance_ctrl_t;
typedef struct st_i2c_master_cfg { uint8_t channel; i2c_master_rate_t rate; uint32_t slave; i2c_master_addr_mode_t addr_mode; uint8_t ipl; IRQn_Type rxi_irq; IRQn_Type txi_irq; IRQn_Type tei_irq; IRQn_Type eri_irq; void * p_context; void * p_extend; } i2c_master_cfg_t;
typedef struct st_i2c_master_instance { iic_master_instance_ctrl_t * p_ctrl; const i2c_master_cfg_t * p_cfg; void * p_api; } i2c_master_instance_t;
typedef struct st_i2c_master_callback_args { void * p_context; i2c_master_event_t event; } i2c_master_callback_args_t;
typedef enum e_i2c_slave_rate
{
    I2C_SLAVE_RATE_STANDARD = 100000,
    I2C_SLAVE_RATE_FAST = 400000,
    I2C_SLAVE_RATE_FASTPLUS = 1000000,
    I2C_SLAVE_RATE_HIGHSPEED = 3400000,
} i2c_slave_rate_t;
typedef enum e_i2c_slave_addr_mode
{
    I2C_SLAVE_ADDR_MODE_7BIT = 1,
    I2C_SLAVE_ADDR_MODE_10BIT = 2,
} i2c_slave_addr_mode_t;
typedef enum e_i2c_slave_event
{
    I2C_SLAVE_EVENT_ABORTED = 1,
    I2C_SLAVE_EVENT_RX_COMPLETE = 2,
    I2C_SLAVE_EVENT_TX_COMPLETE = 3,
    I2C_SLAVE_EVENT_RX_REQUEST = 4,
    I2C_SLAVE_EVENT_TX_REQUEST = 5,
    I2C_SLAVE_EVENT_RX_MORE_REQUEST = 6,
    I2C_SLAVE_EVENT_TX_MORE_REQUEST = 7,
    I2C_SLAVE_EVENT_GENERAL_CALL = 8,
} i2c_slave_event_t;
typedef struct st_iic_slave_instance_ctrl { uint32_t open; } iic_slave_instance_ctrl_t;
typedef struct st_i2c_slave_cfg { uint8_t channel; i2c_slave_rate_t rate; uint16_t slave; i2c_slave_addr_mode_t addr_mode; bool general_call_enable; IRQn_Type rxi_irq; IRQn_Type txi_irq; IRQn_Type tei_irq; IRQn_Type eri_irq; uint8_t ipl; uint8_t eri_ipl; bool clock_stretching_enable; void * p_context; void * p_extend; } i2c_slave_cfg_t;
typedef struct st_i2c_slave_instance { iic_slave_instance_ctrl_t * p_ctrl; const i2c_slave_cfg_t * p_cfg; void * p_api; } i2c_slave_instance_t;
typedef struct st_i2c_slave_callback_args { void * p_context; uint32_t bytes; i2c_slave_event_t event; } i2c_slave_callback_args_t;
typedef enum e_spi_bit_width
{
    SPI_BIT_WIDTH_4_BITS = 3,
    SPI_BIT_WIDTH_5_BITS = 4,
    SPI_BIT_WIDTH_6_BITS = 5,
    SPI_BIT_WIDTH_7_BITS = 6,
    SPI_BIT_WIDTH_8_BITS = 7,
    SPI_BIT_WIDTH_9_BITS = 8,
    SPI_BIT_WIDTH_10_BITS = 9,
    SPI_BIT_WIDTH_11_BITS = 10,
    SPI_BIT_WIDTH_12_BITS = 11,
    SPI_BIT_WIDTH_13_BITS = 12,
    SPI_BIT_WIDTH_14_BITS = 13,
    SPI_BIT_WIDTH_15_BITS = 14,
    SPI_BIT_WIDTH_16_BITS = 15,
    SPI_BIT_WIDTH_17_BITS = 16,
    SPI_BIT_WIDTH_18_BITS = 17,
    SPI_BIT_WIDTH_19_BITS = 18,
    SPI_BIT_WIDTH_20_BITS = 19,
    SPI_BIT_WIDTH_21_BITS = 20,
    SPI_BIT_WIDTH_22_BITS = 21,
    SPI_BIT_WIDTH_23_BITS = 22,
    SPI_BIT_WIDTH_24_BITS = 23,
    SPI_BIT_WIDTH_25_BITS = 24,
    SPI_BIT_WIDTH_26_BITS = 25,
    SPI_BIT_WIDTH_27_BITS = 26,
    SPI_BIT_WIDTH_28_BITS = 27,
    SPI_BIT_WIDTH_29_BITS = 28,
    SPI_BIT_WIDTH_30_BITS = 29,
    SPI_BIT_WIDTH_31_BITS = 30,
    SPI_BIT_WIDTH_32_BITS = 31,
} spi_bit_width_t;
typedef enum e_spi_mode
{
    SPI_MODE_MASTER = 0,
    SPI_MODE_SLAVE = 1,
} spi_mode_t;
typedef enum e_spi_clk_phase
{
    SPI_CLK_PHASE_EDGE_ODD = 0,
    SPI_CLK_PHASE_EDGE_EVEN = 1,
} spi_clk_phase_t;
typedef enum e_spi_clk_polarity
{
    SPI_CLK_POLARITY_LOW = 0,
    SPI_CLK_POLARITY_HIGH = 1,
} spi_clk_polarity_t;
typedef enum e_spi_mode_fault
{
    SPI_MODE_FAULT_ERROR_ENABLE = 0,
    SPI_MODE_FAULT_ERROR_DISABLE = 1,
} spi_mode_fault_t;
typedef enum e_spi_bit_order
{
    SPI_BIT_ORDER_MSB_FIRST = 0,
    SPI_BIT_ORDER_LSB_FIRST = 1,
} spi_bit_order_t;
typedef enum e_spi_event
{
    SPI_EVENT_TRANSFER_COMPLETE = 1,
    SPI_EVENT_TRANSFER_ABORTED = 2,
    SPI_EVENT_ERR_MODE_FAULT = 3,
    SPI_EVENT_ERR_READ_OVERFLOW = 4,
    SPI_EVENT_ERR_PARITY = 5,
    SPI_EVENT_ERR_OVERRUN = 6,
    SPI_EVENT_ERR_FRAMING = 7,
    SPI_EVENT_ERR_MODE_UNDERRUN = 8,
} spi_event_t;
typedef struct st_spi_cfg { uint8_t channel; IRQn_Type rxi_irq; IRQn_Type txi_irq; IRQn_Type tei_irq; IRQn_Type eri_irq; uint8_t rxi_ipl; uint8_t txi_ipl; uint8_t tei_ipl; uint8_t eri_ipl; spi_mode_t operating_mode; spi_clk_phase_t clk_phase; spi_clk_polarity_t clk_polarity; spi_mode_fault_t mode_fault; spi_bit_order_t bit_order; void * p_transfer_tx; void * p_transfer_rx; void * p_context; void * p_extend; } spi_cfg_t;
typedef struct st_spi_instance { void * p_ctrl; const spi_cfg_t * p_cfg; void * p_api; } spi_instance_t;
typedef struct st_spi_callback_args { uint32_t channel; spi_event_t event; void * p_context; } spi_callback_args_t;
typedef enum e_wdt_timeout
{
    WDT_TIMEOUT_128 = 0,
    WDT_TIMEOUT_512 = 1,
    WDT_TIMEOUT_1024 = 2,
    WDT_TIMEOUT_2048 = 3,
    WDT_TIMEOUT_4096 = 4,
    WDT_TIMEOUT_8192 = 5,
    WDT_TIMEOUT_16384 = 6,
} wdt_timeout_t;
typedef enum e_wdt_clock_division
{
    WDT_CLOCK_DIVISION_1 = 0,
    WDT_CLOCK_DIVISION_4 = 1,
    WDT_CLOCK_DIVISION_16 = 2,
    WDT_CLOCK_DIVISION_32 = 3,
    WDT_CLOCK_DIVISION_64 = 4,
    WDT_CLOCK_DIVISION_128 = 15,
    WDT_CLOCK_DIVISION_256 = 5,
    WDT_CLOCK_DIVISION_512 = 6,
    WDT_CLOCK_DIVISION_2048 = 7,
    WDT_CLOCK_DIVISION_8192 = 8,
} wdt_clock_division_t;
typedef enum e_wdt_window_start
{
    WDT_WINDOW_START_25 = 0,
    WDT_WINDOW_START_50 = 1,
    WDT_WINDOW_START_75 = 2,
    WDT_WINDOW_START_100 = 3,
} wdt_window_start_t;
typedef enum e_wdt_window_end
{
    WDT_WINDOW_END_75 = 0,
    WDT_WINDOW_END_50 = 1,
    WDT_WINDOW_END_25 = 2,
    WDT_WINDOW_END_0 = 3,
} wdt_window_end_t;
typedef enum e_wdt_reset_control
{
    WDT_RESET_CONTROL_NMI = 0,
    WDT_RESET_CONTROL_RESET = 1,
} wdt_reset_control_t;
typedef enum e_wdt_stop_control
{
    WDT_STOP_CONTROL_DISABLE = 0,
    WDT_STOP_CONTROL_ENABLE = 1,
} wdt_stop_control_t;
typedef enum e_wdt_status
{
    WDT_STATUS_NO_ERROR = 0,
    WDT_STATUS_UNDERFLOW = 1,
    WDT_STATUS_REFRESH_ERROR = 2,
    WDT_STATUS_UNDERFLOW_AND_REFRESH_ERROR = 3,
    WDT_STATUS_OVERFLOW = 4,
} wdt_status_t;
typedef struct st_wdt_callback_args { void * p_context; } wdt_callback_args_t;
typedef struct st_wdt_timeout_values { uint32_t clock_frequency_hz; uint32_t timeout_clocks; } wdt_timeout_values_t;
typedef struct st_wdt_instance_ctrl { uint32_t wdt_open; } wdt_instance_ctrl_t;
typedef struct st_iwdt_instance_ctrl { uint32_t wdt_open; } iwdt_instance_ctrl_t;
typedef struct st_wdt_cfg { wdt_timeout_t timeout; wdt_clock_division_t clock_division; wdt_window_start_t window_start; wdt_window_end_t window_end; wdt_reset_control_t reset_control; wdt_stop_control_t stop_control; void * p_context; void * p_extend; } wdt_cfg_t;
typedef struct st_wdt_instance { void * p_ctrl; const wdt_cfg_t * p_cfg; void * p_api; } wdt_instance_t;
typedef enum e_rtc_event
{
    RTC_EVENT_ALARM_IRQ = 0,
    RTC_EVENT_ALARM1_IRQ = 1,
    RTC_EVENT_PERIODIC_IRQ = 2,
} rtc_event_t;
typedef enum e_rtc_alarm_channel
{
    RTC_ALARM_CHANNEL_0 = 0,
    RTC_ALARM_CHANNEL_1 = 1,
} rtc_alarm_channel_t;
typedef enum e_rtc_count_source
{
    RTC_CLOCK_SOURCE_SUBCLK = 0,
    RTC_CLOCK_SOURCE_LOCO = 1,
    RTC_CLOCK_SOURCE_MAINCLK = 2,
} rtc_clock_source_t;
typedef enum e_rtc_status
{
    RTC_STATUS_STOPPED = 0,
    RTC_STATUS_RUNNING = 1,
} rtc_status_t;
typedef enum e_rtc_error_adjustment
{
    RTC_ERROR_ADJUSTMENT_NONE = 0,
    RTC_ERROR_ADJUSTMENT_ADD_PRESCALER = 1,
    RTC_ERROR_ADJUSTMENT_SUBTRACT_PRESCALER = 2,
} rtc_error_adjustment_t;
typedef enum e_rtc_error_adjustment_mode
{
    RTC_ERROR_ADJUSTMENT_MODE_MANUAL = 0,
    RTC_ERROR_ADJUSTMENT_MODE_AUTOMATIC = 1,
} rtc_error_adjustment_mode_t;
typedef enum e_rtc_error_adjustment_period
{
    RTC_ERROR_ADJUSTMENT_PERIOD_1_MINUTE = 0,
    RTC_ERROR_ADJUSTMENT_PERIOD_10_SECOND = 1,
    RTC_ERROR_ADJUSTMENT_PERIOD_NONE = 2,
    RTC_ERROR_ADJUSTMENT_PERIOD_20_SECOND = 3,
} rtc_error_adjustment_period_t;
typedef enum e_rtc_periodic_irq_select
{
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_256_SECOND = 6,
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_128_SECOND = 7,
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_64_SECOND = 8,
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_32_SECOND = 9,
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_16_SECOND = 10,
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_8_SECOND = 11,
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_4_SECOND = 12,
    RTC_PERIODIC_IRQ_SELECT_1_DIV_BY_2_SECOND = 13,
    RTC_PERIODIC_IRQ_SELECT_1_SECOND = 14,
    RTC_PERIODIC_IRQ_SELECT_2_SECOND = 15,
    RTC_PERIODIC_IRQ_SELECT_1_MINUTE = 16,
    RTC_PERIODIC_IRQ_SELECT_1_HOUR = 17,
    RTC_PERIODIC_IRQ_SELECT_1_DAY = 18,
    RTC_PERIODIC_IRQ_SELECT_1_MONTH = 19,
} rtc_periodic_irq_select_t;
struct tm { int tm_sec; int tm_min; int tm_hour; int tm_mday; int tm_mon; int tm_year; int tm_wday; int tm_yday; int tm_isdst; };
typedef struct tm rtc_time_t;
typedef struct st_rtc_alarm_time { rtc_time_t time; bool sec_match; bool min_match; bool hour_match; bool mday_match; bool mon_match; bool year_match; bool dayofweek_match; bool sunday_match; bool monday_match; bool tuesday_match; bool wednesday_match; bool thursday_match; bool friday_match; bool saturday_match; rtc_alarm_channel_t channel; } rtc_alarm_time_t;
typedef struct st_rtc_callback_args { rtc_event_t event; void * p_context; } rtc_callback_args_t;
typedef struct st_rtc_info { rtc_clock_source_t clock_source; rtc_status_t status; } rtc_info_t;
typedef struct st_rtc_error_adjustment_cfg { rtc_error_adjustment_mode_t adjustment_mode; rtc_error_adjustment_period_t adjustment_period; rtc_error_adjustment_t adjustment_type; uint32_t adjustment_value; } rtc_error_adjustment_cfg_t;
typedef struct st_rtc_cfg { rtc_clock_source_t clock_source; uint32_t freq_compare_value; uint8_t alarm_ipl; IRQn_Type alarm_irq; uint8_t periodic_ipl; IRQn_Type periodic_irq; uint8_t carry_ipl; IRQn_Type carry_irq; void * p_context; void * p_extend; } rtc_cfg_t;
typedef struct st_rtc_ctrl { uint32_t open; } rtc_instance_ctrl_t;
typedef struct st_rtc_instance { rtc_instance_ctrl_t * p_ctrl; const rtc_cfg_t * p_cfg; void * p_api; } rtc_instance_t;
#define R_SYSTEM_RSTSR1_IWDTRF_Pos (0UL)
#define R_SYSTEM_RSTSR1_IWDTRF_Msk (0x1UL)
#define R_SYSTEM_RSTSR1_WDTRF_Pos (1UL)
#define R_SYSTEM_RSTSR1_WDTRF_Msk (0x2UL)
#define R_SYSTEM_RSTSR1_SWRF_Pos (2UL)
#define R_SYSTEM_RSTSR1_SWRF_Msk (0x4UL)
#define R_SYSTEM_RSTSR0_PORF_Pos (0UL)
#define R_SYSTEM_RSTSR0_PORF_Msk (0x1UL)
#define R_SYSTEM_RSTSR0_LVD0RF_Pos (1UL)
#define R_SYSTEM_RSTSR0_LVD0RF_Msk (0x2UL)
#define R_SYSTEM_RSTSR0_LVD1RF_Pos (2UL)
#define R_SYSTEM_RSTSR0_LVD1RF_Msk (0x4UL)
#define R_SYSTEM_RSTSR0_LVD2RF_Pos (3UL)
#define R_SYSTEM_RSTSR0_LVD2RF_Msk (0x8UL)
#define R_SYSTEM_RSTSR0_DPSRSTF_Pos (7UL)
#define R_SYSTEM_RSTSR0_DPSRSTF_Msk (0x80UL)
typedef struct st_fsp_interp_rstsr1_b { uint16_t IWDTRF; uint16_t WDTRF; uint16_t SWRF; } FSP_INTERP_RSTSR1_b;
typedef struct st_fsp_interp_rstsr0_b { uint8_t PORF; uint8_t LVD0RF; uint8_t LVD1RF; uint8_t LVD2RF; uint8_t DPSRSTF; } FSP_INTERP_RSTSR0_b;
typedef struct st_fsp_interp_system { uint16_t RSTSR1; FSP_INTERP_RSTSR1_b RSTSR1_b; uint8_t RSTSR0; FSP_INTERP_RSTSR0_b RSTSR0_b; uint8_t DPSIFR0; uint8_t DPSIFR1; uint8_t DPSIFR2; uint8_t DPSIFR3; } FSP_INTERP_SYSTEM;
typedef enum e_bsp_reg_protect
{
    BSP_REG_PROTECT_CGC = 0,
    BSP_REG_PROTECT_OM_LPC_BATT = 1,
    BSP_REG_PROTECT_LVD = 2,
    BSP_REG_PROTECT_SAR = 3,
} bsp_reg_protect_t;
#define FSP_PARAMETER_NOT_USED(p) ((void) (p))
#define BSP_IRQ_DISABLED (0xFF)
#define FSP_INVALID_VECTOR ((IRQn_Type) -33)
#define BSP_TZ_SECURE_BUILD (0)
#define BSP_TZ_NONSECURE_BUILD (0)
#define BSP_FEATURE_FLASH_LP_VERSION (0)
#define BSP_MCU_GROUP_RA6E1 (1)
#define BSP_CFG_RTOS (0)
#define BSP_CFG_MCU_VCC_MV (3300)
#define BSP_LOCO_HZ (32768)
