typedef enum e_spi_ssl_mode
{
    SPI_SSL_MODE_SPI = 0,
    SPI_SSL_MODE_CLK_SYN = 1,
} spi_ssl_mode_t;
typedef enum e_spi_burst_transfer_without_delay
{
    SPI_BURST_TRANSFER_WITH_DELAY = 0,
    SPI_BURST_TRANSFER_WITHOUT_DELAY = 1,
} spi_burst_transfer_without_delay_t;
typedef enum e_spi_communication
{
    SPI_COMMUNICATION_FULL_DUPLEX = 0,
    SPI_COMMUNICATION_TRANSMIT_ONLY = 1,
} spi_communication_t;
typedef enum e_spi_sslp
{
    SPI_SSLP_LOW = 0,
    SPI_SSLP_HIGH = 1,
} spi_ssl_polarity_t;
typedef enum e_spi_ssl_select
{
    SPI_SSL_SELECT_SSL0 = 0,
    SPI_SSL_SELECT_SSL1 = 1,
    SPI_SSL_SELECT_SSL2 = 2,
    SPI_SSL_SELECT_SSL3 = 3,
} spi_ssl_select_t;
typedef enum e_spi_mosi_idle_value_fixing
{
    SPI_MOSI_IDLE_VALUE_FIXING_DISABLE = 0,
    SPI_MOSI_IDLE_VALUE_FIXING_LOW = 1,
    SPI_MOSI_IDLE_VALUE_FIXING_HIGH = 2,
} spi_mosi_idle_value_fixing_t;
typedef enum e_spi_parity_mode
{
    SPI_PARITY_MODE_DISABLE = 0,
    SPI_PARITY_MODE_ODD = 1,
    SPI_PARITY_MODE_EVEN = 2,
} spi_parity_t;
typedef enum e_spi_byte_swap
{
    SPI_BYTE_SWAP_DISABLE = 0,
    SPI_BYTE_SWAP_ENABLE = 1,
} spi_byte_swap_t;
typedef enum e_spi_clock_delay_count
{
    SPI_DELAY_COUNT_1 = 0,
    SPI_DELAY_COUNT_2 = 1,
    SPI_DELAY_COUNT_3 = 2,
    SPI_DELAY_COUNT_4 = 3,
    SPI_DELAY_COUNT_5 = 4,
    SPI_DELAY_COUNT_6 = 5,
    SPI_DELAY_COUNT_7 = 6,
    SPI_DELAY_COUNT_8 = 7,
} spi_delay_count_t;
typedef struct st_rspck_div_setting { uint8_t spbr; uint8_t brdv; } rspck_div_setting_t;
typedef struct st_spi_extended_cfg { spi_ssl_mode_t spi_clksyn; spi_communication_t spi_comm; spi_ssl_polarity_t ssl_polarity; spi_ssl_select_t ssl_select; spi_mosi_idle_value_fixing_t mosi_idle; spi_parity_t parity; spi_byte_swap_t byte_swap; rspck_div_setting_t spck_div; spi_delay_count_t spck_delay; spi_delay_count_t ssl_negation_delay; spi_delay_count_t next_access_delay; spi_burst_transfer_without_delay_t burst_interframe_delay; } spi_extended_cfg_t;
typedef struct st_spi_instance_ctrl { uint32_t open; } spi_instance_ctrl_t;